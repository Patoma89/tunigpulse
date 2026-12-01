use crate::security::app_data_dir;
use crate::thermals::poll_gpu_quick;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fs::{self, OpenOptions};
use std::hint::black_box;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
mod win_qos {
    use std::ffi::c_void;

    const THREAD_POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
    const THREAD_POWER_THROTTLING_EXECUTION_SPEED: u32 = 0x1;
    const THREAD_POWER_THROTTLING_INFO_CLASS: u32 = 3;
    const THREAD_PRIORITY_ABOVE_NORMAL: i32 = 1;
    const THREAD_PRIORITY_ERROR_RETURN: i32 = i32::MAX;

    #[repr(C)]
    struct ThreadPowerThrottlingState {
        version: u32,
        control_mask: u32,
        state_mask: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn GetThreadPriority(hThread: *mut c_void) -> i32;
        fn SetThreadPriority(hThread: *mut c_void, nPriority: i32) -> i32;
        fn SetThreadAffinityMask(hThread: *mut c_void, dwThreadAffinityMask: usize) -> usize;
        fn SetThreadInformation(
            hThread: *mut c_void,
            ThreadInformationClass: u32,
            ThreadInformation: *const c_void,
            ThreadInformationSize: u32,
        ) -> i32;
    }

    pub struct ThreadBoostGuard {
        handle: *mut c_void,
        prev_priority: Option<i32>,
        prev_affinity: Option<usize>,
        throttling_disabled: bool,
    }

    impl Drop for ThreadBoostGuard {
        fn drop(&mut self) {
            unsafe {
                if self.throttling_disabled {
                    let state = ThreadPowerThrottlingState {
                        version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
                        control_mask: 0,
                        state_mask: 0,
                    };
                    let _ = SetThreadInformation(
                        self.handle,
                        THREAD_POWER_THROTTLING_INFO_CLASS,
                        (&state as *const ThreadPowerThrottlingState).cast::<c_void>(),
                        std::mem::size_of::<ThreadPowerThrottlingState>() as u32,
                    );
                }
                if let Some(mask) = self.prev_affinity {
                    if mask != 0 {
                        let _ = SetThreadAffinityMask(self.handle, mask);
                    }
                }
                if let Some(prio) = self.prev_priority {
                    let _ = SetThreadPriority(self.handle, prio);
                }
            }
        }
    }

    /// Disables Windows EcoQoS (`ThreadPowerThrottling`) on the current thread, raises priority
    /// to `THREAD_PRIORITY_ABOVE_NORMAL`, and optionally pins to logical CPU #0 (P-core on hybrid CPUs).
    pub fn boost_benchmark_thread(pin_core_zero: bool) -> ThreadBoostGuard {
        unsafe {
            let handle = GetCurrentThread();
            let prev_prio_raw = GetThreadPriority(handle);
            let prev_priority = if prev_prio_raw != THREAD_PRIORITY_ERROR_RETURN {
                if SetThreadPriority(handle, THREAD_PRIORITY_ABOVE_NORMAL) != 0 {
                    Some(prev_prio_raw)
                } else {
                    None
                }
            } else {
                None
            };

            let state = ThreadPowerThrottlingState {
                version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
                control_mask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
                state_mask: 0,
            };
            let throttling_disabled = SetThreadInformation(
                handle,
                THREAD_POWER_THROTTLING_INFO_CLASS,
                (&state as *const ThreadPowerThrottlingState).cast::<c_void>(),
                std::mem::size_of::<ThreadPowerThrottlingState>() as u32,
            ) != 0;

            let prev_affinity = if pin_core_zero {
                let prev = SetThreadAffinityMask(handle, 1);
                if prev != 0 {
                    Some(prev)
                } else {
                    None
                }
            } else {
                None
            };

            ThreadBoostGuard {
                handle,
                prev_priority,
                prev_affinity,
                throttling_disabled,
            }
        }
    }
}

#[cfg(not(windows))]
mod win_qos {
    pub struct ThreadBoostGuard;
    pub fn boost_benchmark_thread(_pin_core_zero: bool) -> ThreadBoostGuard {
        ThreadBoostGuard
    }
}

use win_qos::boost_benchmark_thread;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkProgressEvent {
    pub stage: String,
    pub percent: u8,
    pub message: String,
}

fn default_legacy_scoring_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkResult {
    pub id: String,
    pub timestamp: String,
    pub note: Option<String>,
    #[serde(default = "default_legacy_scoring_version")]
    pub scoring_version: u32,
    pub cpu_single_score: u32,
    pub cpu_multi_score: u32,
    #[serde(default)]
    pub cpu_score: u32,
    pub cpu_threads_used: usize,
    pub gpu_available: bool,
    pub gpu_score: u32,
    pub gpu_name: String,
    pub gpu_backend: String,
    pub gpu_gflops_est: f64,
    pub gpu_vram_bw_gbps: f64,
    pub gpu_peak_temp_c: Option<f64>,
    pub gpu_error: Option<String>,
    #[serde(default)]
    pub ram_bw_gbps: f64,
    #[serde(default)]
    pub ram_latency_ns: f64,
    #[serde(default)]
    pub ram_score: u32,
    pub ssd_seq_read_mbps: f64,
    pub ssd_seq_write_mbps: f64,
    pub ssd_rand4k_mbps: f64,
    pub ssd_score: u32,
    #[serde(default)]
    pub net_ping_ms: Option<f64>,
    #[serde(default)]
    pub net_jitter_ms: Option<f64>,
    #[serde(default)]
    pub net_score: u32,
    pub overall_score: u32,
    pub tier_label: String,
    pub duration_secs: f64,
}

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn median_f64(vals: Vec<f64>) -> f64 {
    let mut clean: Vec<f64> = vals.into_iter().filter(|v| v.is_finite()).collect();
    if clean.is_empty() {
        return 0.0;
    }
    clean.sort_by(|a, b| a.total_cmp(b));
    let mid = clean.len() / 2;
    if clean.len() % 2 == 1 {
        clean[mid]
    } else {
        (clean[mid - 1] + clean[mid]) * 0.5
    }
}

pub fn bench_history_path() -> PathBuf {
    app_data_dir().join("bench_history.json")
}

pub fn load_benchmark_history_from(path: &Path) -> Vec<BenchmarkResult> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<BenchmarkResult>>(&raw).unwrap_or_default()
}

pub fn save_benchmark_history_to(path: &Path, items: &[BenchmarkResult]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear directorio de historial: {}", e))?;
    }
    let json = serde_json::to_string_pretty(items)
        .map_err(|e| format!("Error serializando historial de benchmark: {}", e))?;
    fs::write(path, json).map_err(|e| format!("No se pudo guardar bench_history.json: {}", e))
}

pub fn load_benchmark_history() -> Vec<BenchmarkResult> {
    load_benchmark_history_from(&bench_history_path())
}

pub fn save_benchmark_result(res: &BenchmarkResult) -> Result<(), String> {
    let path = bench_history_path();
    let mut items = load_benchmark_history_from(&path);
    items.insert(0, res.clone());
    items.truncate(20);
    save_benchmark_history_to(&path, &items)
}

pub fn delete_benchmark_run(id: &str) -> Result<Vec<BenchmarkResult>, String> {
    let path = bench_history_path();
    let mut items = load_benchmark_history_from(&path);
    items.retain(|r| r.id != id);
    save_benchmark_history_to(&path, &items)?;
    Ok(items)
}

pub fn clear_benchmark_history() -> Result<(), String> {
    let path = bench_history_path();
    if path.exists() {
        fs::remove_file(&path)
            .map_err(|e| format!("No se pudo limpiar historial de benchmark: {}", e))?;
    }
    Ok(())
}

#[inline(never)]
fn cpu_bench_kernel(seed: u64, iters: u32) -> f64 {
    let mut acc: f64 = 1.000_001 + (seed & 0xff) as f64 * 0.000_013;
    let mut x: u64 = seed ^ 0x9E37_79B9_7F4A_7C15;
    for i in 0..iters {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let f = ((x >> 32) as u32) as f64 * 0.000_000_001;
        acc = acc.mul_add(1.000_000_17, f + ((i & 7) as f64) * 0.000_001);
        if acc > 1.0e9 {
            acc *= 1.0e-6;
        }
    }
    black_box(acc + (x as f64) * 1.0e-18)
}

fn run_cpu_multithread_pass(threads: usize, duration: Duration, pass_salt: u64) -> f64 {
    const BATCH_ITERS: u32 = 120_000;
    let barrier = Arc::new(Barrier::new(threads));
    let mut handles = Vec::with_capacity(threads);

    for tid in 0..threads {
        let bar = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            let _boost = boost_benchmark_thread(false);
            bar.wait();
            let t0 = Instant::now();
            let mut local_batches: u64 = 0;
            let mut sink: f64 = 0.0;
            while t0.elapsed() < duration {
                sink += cpu_bench_kernel(
                    pass_salt ^ ((tid as u64) << 24) ^ local_batches.wrapping_add(13),
                    BATCH_ITERS,
                );
                local_batches += 1;
            }
            black_box(sink);
            (local_batches, t0.elapsed().as_secs_f64())
        }));
    }

    let mut total_batches: u64 = 0;
    let mut max_secs: f64 = 0.05;
    for h in handles {
        if let Ok((b, secs)) = h.join() {
            total_batches += b;
            if secs > max_secs {
                max_secs = secs;
            }
        }
    }

    (total_batches as f64 * BATCH_ITERS as f64) / max_secs / 1_000_000.0
}

fn run_cpu_benchmark() -> (u32, u32, u32, usize) {
    const BATCH_ITERS: u32 = 120_000;
    let threads = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .max(1);

    // 1. Single-Core BEFORE Multi-Core (cold CPU, HighQoS + pinned to P-Core #0)
    // Running SC before all-core load prevents Intel Thread Director / EcoQoS demotion and thermal soak.
    let sc_median_mops = {
        let _sc_boost = boost_benchmark_thread(true);

        // 150ms SC Turbo Boost warmup
        let warm_start = Instant::now();
        let mut warm_batches: u64 = 0;
        let mut warm_sink: f64 = 0.0;
        while warm_start.elapsed() < Duration::from_millis(150) {
            warm_sink += cpu_bench_kernel(0x55AA ^ warm_batches.wrapping_add(3), BATCH_ITERS);
            warm_batches += 1;
        }
        black_box(warm_sink);

        // 3 timed passes of 350ms -> Median
        let mut sc_samples = Vec::with_capacity(3);
        for pass in 0..3u64 {
            let sc_start = Instant::now();
            let mut sc_batches: u64 = 0;
            let mut sc_sink: f64 = 0.0;
            while sc_start.elapsed() < Duration::from_millis(350) {
                sc_sink += cpu_bench_kernel(
                    (pass << 16) ^ sc_batches.wrapping_add(7),
                    BATCH_ITERS,
                );
                sc_batches += 1;
            }
            let sc_secs = sc_start.elapsed().as_secs_f64().max(0.05);
            black_box(sc_sink);
            sc_samples.push((sc_batches as f64 * BATCH_ITERS as f64) / sc_secs / 1_000_000.0);
        }
        median_f64(sc_samples)
    };
    let cpu_single_score = (sc_median_mops * 5.5).round().max(100.0) as u32;

    // Brief settle before all-core phase
    thread::sleep(Duration::from_millis(80));

    // 2. Multi-Core Warmup (200ms) + 3 thermal-safe 350ms passes with 120ms cool-down pauses
    let _ = black_box(run_cpu_multithread_pass(
        threads,
        Duration::from_millis(200),
        1,
    ));
    thread::sleep(Duration::from_millis(80));

    let mut mc_samples = Vec::with_capacity(3);
    for pass in 0..3u64 {
        mc_samples.push(run_cpu_multithread_pass(
            threads,
            Duration::from_millis(350),
            (pass + 1) * 1000,
        ));
        if pass < 2 {
            thread::sleep(Duration::from_millis(120));
        }
    }
    let mc_median_mops = median_f64(mc_samples);
    let cpu_multi_score = (mc_median_mops * 1.35)
        .round()
        .max(cpu_single_score as f64) as u32;

    let cpu_score = ((cpu_single_score as f64 * 1.60) + (cpu_multi_score as f64 * 0.55))
        .round()
        .max(100.0) as u32;

    (cpu_single_score, cpu_multi_score, cpu_score, threads)
}

struct GpuBenchResult {
    available: bool,
    score: u32,
    name: String,
    backend: String,
    gflops_est: f64,
    vram_bw_gbps: f64,
    peak_temp_c: Option<f64>,
    error: Option<String>,
}

async fn run_gpu_wgpu_benchmark_async() -> GpuBenchResult {
    let dx12_instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        ..Default::default()
    });

    let adapter = match dx12_instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        })
        .await
    {
        Some(a) => Some(a),
        None => {
            let vk_instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
                backends: wgpu::Backends::VULKAN,
                ..Default::default()
            });
            vk_instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: None,
                    force_fallback_adapter: false,
                })
                .await
        }
    };

    let Some(adapter) = adapter else {
        return GpuBenchResult {
            available: false,
            score: 0,
            name: "Sin adaptador DX12/Vulkan".to_string(),
            backend: "N/D".to_string(),
            gflops_est: 0.0,
            vram_bw_gbps: 0.0,
            peak_temp_c: None,
            error: Some("No se encontró una GPU compatible con DirectX 12 o Vulkan.".to_string()),
        };
    };

    let info = adapter.get_info();
    let gpu_name = info.name.clone();
    let gpu_backend = match info.backend {
        wgpu::Backend::Dx12 => "DirectX 12".to_string(),
        wgpu::Backend::Vulkan => "Vulkan".to_string(),
        other => format!("{:?}", other),
    };

    let Ok((device, queue)) = adapter
        .request_device(
            &wgpu::DeviceDescriptor {
                label: Some("TunigPulse GPU Express Bench v3"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        )
        .await
    else {
        return GpuBenchResult {
            available: false,
            score: 0,
            name: gpu_name,
            backend: gpu_backend,
            gflops_est: 0.0,
            vram_bw_gbps: 0.0,
            peak_temp_c: None,
            error: Some("No se pudo inicializar el dispositivo lógico DirectX 12.".to_string()),
        };
    };

    let mut peak_temp_c = poll_gpu_quick().map(|g| g.temp_c);

    // Pass A: High-occupancy FP32 FMA ALU (262,144 threads, 4 independent accumulators)
    // 262,144 threads * 512 iters * 64 FLOPs = 8.589934592 GFLOPs per dispatch
    const ALU_GROUPS: u32 = 4096;
    const ALU_THREADS: u64 = (ALU_GROUPS as u64) * 64;
    const ALU_ITERS: u64 = 512;
    const FLOPS_PER_DISPATCH: f64 = (ALU_THREADS as f64) * (ALU_ITERS as f64) * 64.0;

    let alu_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("alu_bench_v3"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(
            r#"
@group(0) @binding(0)
var<storage, read_write> buf: array<vec4<f32>>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    let seed = buf[idx];
    var a = seed + vec4<f32>(0.11, 0.23, 0.37, 0.49);
    var b = seed + vec4<f32>(0.53, 0.67, 0.79, 0.83);
    var c = seed + vec4<f32>(0.17, 0.29, 0.41, 0.61);
    var d = seed + vec4<f32>(0.19, 0.31, 0.43, 0.71);
    let k1 = vec4<f32>(0.99991, 0.99993, 0.99995, 0.99997);
    let k2 = vec4<f32>(0.99992, 0.99994, 0.99996, 0.99998);
    let o1 = vec4<f32>(0.00011, 0.00013, 0.00015, 0.00017);
    let o2 = vec4<f32>(0.00012, 0.00014, 0.00016, 0.00018);
    for (var i: u32 = 0u; i < 512u; i = i + 1u) {
        a = fma(a, k1, o1);
        b = fma(b, k2, o2);
        c = fma(c, k1, o2);
        d = fma(d, k2, o1);
        a = fma(a, k2, o2);
        b = fma(b, k1, o1);
        c = fma(c, k2, o1);
        d = fma(d, k1, o2);
    }
    buf[idx] = (a + b + c + d) * 0.0001;
}
"#,
        )),
    });

    let alu_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("alu_buf"),
        size: ALU_THREADS * 16, // 4 MiB
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });

    let alu_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("alu_bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });

    let alu_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("alu_bg"),
        layout: &alu_bgl,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: alu_buf.as_entire_binding(),
        }],
    });

    let alu_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("alu_pl"),
        bind_group_layouts: &[&alu_bgl],
        push_constant_ranges: &[],
    });

    let alu_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("alu_pipeline"),
        layout: Some(&alu_pl),
        module: &alu_shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });

    let run_alu_batch = |count: u32| -> Duration {
        let t0 = Instant::now();
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&alu_pipeline);
            pass.set_bind_group(0, &alu_bg, &[]);
            for _ in 0..count {
                pass.dispatch_workgroups(ALU_GROUPS, 1, 1);
            }
        }
        queue.submit(Some(enc.finish()));
        device.poll(wgpu::Maintain::Wait);
        t0.elapsed()
    };

    // Warmup (~900ms) to wake GPU P0 boost clocks & auto-tune batch size (~180ms/sample)
    let _ = run_alu_batch(1); // JIT warmup
    let warmup_start = Instant::now();
    let mut probe_batch: u32 = 4;
    let mut last_sec_per_disp = 0.01;
    while warmup_start.elapsed() < Duration::from_millis(900) {
        let elapsed = run_alu_batch(probe_batch).as_secs_f64().max(0.0005);
        last_sec_per_disp = elapsed / (probe_batch as f64);
        probe_batch = (0.14 / last_sec_per_disp).clamp(4.0, 700.0) as u32;
    }

    let target_alu_batch = (0.18 / last_sec_per_disp).clamp(6.0, 900.0) as u32;
    let mut gflops_samples = Vec::with_capacity(3);
    for _ in 0..3 {
        let secs = run_alu_batch(target_alu_batch).as_secs_f64().max(0.01);
        gflops_samples.push(((target_alu_batch as f64) * FLOPS_PER_DISPATCH) / secs / 1.0e9);
        if let Some(t) = poll_gpu_quick().map(|g| g.temp_c) {
            peak_temp_c = Some(peak_temp_c.map_or(t, |prev| prev.max(t)));
        }
    }
    let gflops_est = (median_f64(gflops_samples) * 10.0).round() / 10.0;

    // Pass B: True VRAM Bandwidth (32 MiB src + 32 MiB dst = 64 MiB/pass — defeats 36 MB GPU L2)
    const BW_GROUPS: u32 = 32_768;
    const BW_BYTES_PER_BUF: u64 = (BW_GROUPS as u64) * 64 * 16; // 33,554,432 bytes (32 MiB)
    const BW_BYTES_PER_PASS: f64 = (BW_BYTES_PER_BUF * 2) as f64; // 67,108,864 bytes (64 MiB)

    let bw_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("vram_bw_v3"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(
            r#"
@group(0) @binding(0)
var<storage, read> src: array<vec4<f32>>;
@group(0) @binding(1)
var<storage, read_write> dst: array<vec4<f32>>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    dst[idx] = src[idx] * vec4<f32>(1.0001) + vec4<f32>(0.0001);
}
"#,
        )),
    });

    let src_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("bw_src"),
        size: BW_BYTES_PER_BUF,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let dst_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("bw_dst"),
        size: BW_BYTES_PER_BUF,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });

    let bw_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("bw_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    let bw_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("bw_bg"),
        layout: &bw_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: src_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: dst_buf.as_entire_binding(),
            },
        ],
    });

    let bw_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("bw_pl"),
        bind_group_layouts: &[&bw_bgl],
        push_constant_ranges: &[],
    });

    let bw_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("bw_pipeline"),
        layout: Some(&bw_pl),
        module: &bw_shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });

    let run_bw_batch = |count: u32| -> Duration {
        let t0 = Instant::now();
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&bw_pipeline);
            pass.set_bind_group(0, &bw_bg, &[]);
            for _ in 0..count {
                pass.dispatch_workgroups(BW_GROUPS, 1, 1);
            }
        }
        queue.submit(Some(enc.finish()));
        device.poll(wgpu::Maintain::Wait);
        t0.elapsed()
    };

    let _ = run_bw_batch(1);
    let bw_warm_start = Instant::now();
    let mut bw_probe: u32 = 4;
    let mut sec_per_bw = 0.005;
    while bw_warm_start.elapsed() < Duration::from_millis(300) {
        let elapsed = run_bw_batch(bw_probe).as_secs_f64().max(0.0005);
        sec_per_bw = elapsed / (bw_probe as f64);
        bw_probe = (0.12 / sec_per_bw).clamp(4.0, 500.0) as u32;
    }

    let target_bw_batch = (0.15 / sec_per_bw).clamp(4.0, 600.0) as u32;
    let mut bw_samples = Vec::with_capacity(3);
    for _ in 0..3 {
        let secs = run_bw_batch(target_bw_batch).as_secs_f64().max(0.01);
        bw_samples.push(((target_bw_batch as f64) * BW_BYTES_PER_PASS) / secs / 1.0e9);
    }
    let vram_bw_gbps = (median_f64(bw_samples) * 10.0).round() / 10.0;

    if let Some(t) = poll_gpu_quick().map(|g| g.temp_c) {
        peak_temp_c = Some(peak_temp_c.map_or(t, |prev| prev.max(t)));
    }

    let gpu_score = ((gflops_est * 0.35) + (vram_bw_gbps * 9.0))
        .round()
        .max(100.0) as u32;

    GpuBenchResult {
        available: true,
        score: gpu_score,
        name: gpu_name,
        backend: gpu_backend,
        gflops_est,
        vram_bw_gbps,
        peak_temp_c,
        error: None,
    }
}

fn run_gpu_wgpu_benchmark() -> GpuBenchResult {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return GpuBenchResult {
            available: false,
            score: 0,
            name: "GPU".to_string(),
            backend: "N/D".to_string(),
            gflops_est: 0.0,
            vram_bw_gbps: 0.0,
            peak_temp_c: None,
            error: Some("No se pudo iniciar runtime async para DX12.".to_string()),
        };
    };

    rt.block_on(run_gpu_wgpu_benchmark_async())
}

fn run_ram_benchmark() -> (f64, f64, u32) {
    // 1. Streaming Bandwidth: 96 MiB src + 96 MiB dst = 192 MiB total (exceeds 96 MB X3D L3)
    const ELEMS_U64: usize = 12_582_912; // 96 MiB in u64s
    const STREAM_BYTES: f64 = (ELEMS_U64 as f64) * 8.0 * 2.0; // read + write = 201.3 MB/pass

    let src: Vec<u64> = (0..ELEMS_U64)
        .map(|i| (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .collect();
    let mut dst: Vec<u64> = vec![0u64; ELEMS_U64];

    let worker_threads = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 4);
    let chunk_len = ELEMS_U64 / worker_threads;

    let mut run_stream_pass = |passes_inside: usize| -> f64 {
        let barrier = Arc::new(Barrier::new(worker_threads));
        let t0 = Instant::now();
        thread::scope(|s| {
            let mut dst_rem = &mut dst[..];
            let mut src_rem = &src[..];
            for tid in 0..worker_threads {
                let take = if tid + 1 == worker_threads {
                    dst_rem.len()
                } else {
                    chunk_len
                };
                let (d_chunk, d_rest) = dst_rem.split_at_mut(take);
                let (s_chunk, s_rest) = src_rem.split_at(take);
                dst_rem = d_rest;
                src_rem = s_rest;
                let bar = Arc::clone(&barrier);
                s.spawn(move || {
                    let _boost = boost_benchmark_thread(false);
                    bar.wait();
                    for p in 0..passes_inside {
                        let add = (p as u64).wrapping_add(1);
                        for (d, sv) in d_chunk.iter_mut().zip(s_chunk.iter()) {
                            *d = sv.wrapping_add(add);
                        }
                        black_box(&d_chunk[0]);
                    }
                });
            }
        });
        let secs = t0.elapsed().as_secs_f64().max(0.001);
        (STREAM_BYTES * (passes_inside as f64)) / secs / 1.0e9
    };

    // Warmup pass (maps & faults physical pages before timing)
    let _ = run_stream_pass(1);
    let mut bw_samples = Vec::with_capacity(3);
    for _ in 0..3 {
        bw_samples.push(run_stream_pass(3));
    }
    let ram_bw_gbps = (median_f64(bw_samples) * 10.0).round() / 10.0;

    // Drop large streaming buffers before allocating latency ring
    drop(src);
    drop(dst);

    // 2. Random Pointer-Chase Latency across 128 MiB (2,097,152 cache lines @ 64-byte stride)
    const STRIDE_U32: usize = 16; // 64 bytes per cache line
    const NODES: usize = 2_097_152; // 2M * 64B = 128 MiB
    let mut ring = vec![0u32; NODES * STRIDE_U32];
    let mut perm: Vec<u32> = (0..NODES as u32).collect();
    let mut rng: u64 = 0x517C_C1B7_2722_0A95;
    for i in (1..NODES).rev() {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = ((rng >> 32) as usize) % i;
        perm.swap(i, j);
    }
    for k in 0..NODES {
        let cur = perm[k] as usize;
        let next = perm[(k + 1) % NODES];
        ring[cur * STRIDE_U32] = next * (STRIDE_U32 as u32);
    }
    drop(perm);

    // Warmup + timed pointer chase on pinned HighQoS P-core #0
    let ram_latency_ns = {
        let _lat_boost = boost_benchmark_thread(true);
        let mut ptr: usize = 0;
        for _ in 0..50_000 {
            ptr = ring[ptr] as usize;
        }
        black_box(ptr);

        const HOPS: usize = 400_000;
        let mut lat_samples = Vec::with_capacity(3);
        for _ in 0..3 {
            let t0 = Instant::now();
            for _ in 0..HOPS {
                ptr = ring[ptr] as usize;
            }
            let ns = t0.elapsed().as_nanos() as f64;
            black_box(ptr);
            lat_samples.push(ns / (HOPS as f64));
        }
        (median_f64(lat_samples) * 10.0).round() / 10.0
    };

    let ram_score = ((ram_bw_gbps * 110.0) + ((120.0 - ram_latency_ns).clamp(10.0, 90.0) * 35.0))
        .round()
        .max(300.0) as u32;

    (ram_bw_gbps, ram_latency_ns, ram_score)
}

fn alloc_4k_aligned(size: usize) -> (Vec<u8>, usize) {
    let mut buf = vec![0u8; size + 4096];
    let addr = buf.as_ptr() as usize;
    let offset = (4096 - (addr % 4096)) % 4096;
    for (i, b) in buf[offset..offset + size].iter_mut().enumerate() {
        *b = ((i.wrapping_mul(31)) & 0xFF) as u8;
    }
    (buf, offset)
}

fn run_ssd_benchmark() -> Result<(f64, f64, f64, u32), String> {
    const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;
    const FILE_FLAG_WRITE_THROUGH: u32 = 0x8000_0000;

    let temp_path = std::env::temp_dir().join(format!(
        "tunigpulse_ssd_bench_{}_{}.tmp",
        std::process::id(),
        Local::now().timestamp_millis()
    ));
    let _guard = TempFileGuard(temp_path.clone());

    const TOTAL_MB: usize = 32;
    const CHUNK_BYTES: usize = 1024 * 1024;
    let (mut io_buf, align_off) = alloc_4k_aligned(CHUNK_BYTES);

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .read(true)
        .truncate(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH)
        .open(&temp_path)
        .or_else(|_| {
            OpenOptions::new()
                .create(true)
                .write(true)
                .read(true)
                .truncate(true)
                .open(&temp_path)
        })
        .map_err(|e| format!("No se pudo crear archivo temporal SSD: {}", e))?;

    // Warmup write (16 MB) to initialize file allocation on disk
    for _ in 0..16 {
        file.write_all(&io_buf[align_off..align_off + CHUNK_BYTES])
            .map_err(|e| format!("Error warmup SSD: {}", e))?;
    }
    let _ = file.sync_all();

    // 1. Sequential Write: 3 passes of 32 MB -> Median
    let mut write_samples = Vec::with_capacity(3);
    for _ in 0..3 {
        file.seek(SeekFrom::Start(0))
            .map_err(|e| format!("Error seek escritura SSD: {}", e))?;
        let w_start = Instant::now();
        for _ in 0..TOTAL_MB {
            file.write_all(&io_buf[align_off..align_off + CHUNK_BYTES])
                .map_err(|e| format!("Error escribiendo benchmark SSD: {}", e))?;
        }
        file.sync_all()
            .map_err(|e| format!("Error sincronizando escritura SSD: {}", e))?;
        let w_secs = w_start.elapsed().as_secs_f64().max(0.005);
        write_samples.push((TOTAL_MB as f64) / w_secs);
    }
    let seq_write_mbps = (median_f64(write_samples) * 10.0).round() / 10.0;

    // 2. Sequential Read (unbuffered): 3 passes of 32 MB -> Median
    let mut read_samples = Vec::with_capacity(3);
    for _ in 0..3 {
        file.seek(SeekFrom::Start(0))
            .map_err(|e| format!("Error seek lectura SSD: {}", e))?;
        let r_start = Instant::now();
        let mut checksum: u64 = 0;
        for _ in 0..TOTAL_MB {
            file.read_exact(&mut io_buf[align_off..align_off + CHUNK_BYTES])
                .map_err(|e| format!("Error leyendo benchmark SSD: {}", e))?;
            checksum = checksum.wrapping_add(io_buf[align_off] as u64);
        }
        black_box(checksum);
        let r_secs = r_start.elapsed().as_secs_f64().max(0.005);
        read_samples.push((TOTAL_MB as f64) / r_secs);
    }
    let seq_read_mbps = (median_f64(read_samples) * 10.0).round() / 10.0;

    // 3. Random 4K Read (unbuffered, 4K-aligned): 3 passes of 256 ops -> Median
    const RAND_OPS: usize = 256;
    let total_4k_blocks = (TOTAL_MB * CHUNK_BYTES) / 4096;
    let mut rand_samples = Vec::with_capacity(3);
    for pass in 0..3u64 {
        let mut rng: u64 = 0x1234_5678_9ABC_DEF0 ^ (pass << 20);
        let rand_start = Instant::now();
        let mut k_sum: u64 = 0;
        for _ in 0..RAND_OPS {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let blk = (rng as usize) % total_4k_blocks;
            file.seek(SeekFrom::Start((blk * 4096) as u64))
                .map_err(|e| format!("Error seek 4K SSD: {}", e))?;
            file.read_exact(&mut io_buf[align_off..align_off + 4096])
                .map_err(|e| format!("Error lectura 4K SSD: {}", e))?;
            k_sum = k_sum.wrapping_add(io_buf[align_off + 17] as u64);
        }
        black_box(k_sum);
        let rand_secs = rand_start.elapsed().as_secs_f64().max(0.001);
        let rand_mb = (RAND_OPS as f64 * 4096.0) / (1024.0 * 1024.0);
        rand_samples.push(rand_mb / rand_secs);
    }
    let rand4k_mbps = (median_f64(rand_samples) * 10.0).round() / 10.0;

    let ssd_score = ((seq_read_mbps * 0.50) + (seq_write_mbps * 0.50) + (rand4k_mbps * 12.0))
        .round()
        .max(100.0) as u32;

    Ok((seq_read_mbps, seq_write_mbps, rand4k_mbps, ssd_score))
}

pub fn compute_overall_score(
    cpu_score: u32,
    gpu_score: u32,
    ram_score: u32,
    ssd_score: u32,
) -> (u32, String) {
    // Frozen Hardware-Only Formula (sum = 100%):
    // GPU DX12 45% + CPU (S+M) 30% + RAM 15% + SSD Unbuffered 10%
    let overall = (gpu_score as f64 * 0.45
        + cpu_score as f64 * 0.30
        + ram_score as f64 * 0.15
        + ssd_score as f64 * 0.10)
        .round()
        .max(100.0) as u32;

    // Zero-gap continuous GPU-aware classification
    let tier = if gpu_score < 2_000 {
        if overall >= 3_000 {
            "Workstation / Productividad (GPU básica)"
        } else {
            "Oficina / Entrada"
        }
    } else if overall >= 11_000 {
        "Entusiasta / 4K Extreme"
    } else if overall >= 8_000 {
        "Gaming High-End (1440p)"
    } else if overall >= 5_000 {
        "Gaming Competitivo (1080p)"
    } else {
        "Esports / Gaming 1080p Entrada"
    }
    .to_string();

    (overall, tier)
}

pub fn run_express_benchmark<F>(
    note: Option<String>,
    mut on_progress: F,
) -> Result<BenchmarkResult, String>
where
    F: FnMut(&str, u8, &str),
{
    let total_start = Instant::now();

    on_progress("cpu", 10, "Calentando y midiendo CPU (3 pasadas S/M)...");
    let (cpu_single_score, cpu_multi_score, cpu_score, cpu_threads_used) = run_cpu_benchmark();

    on_progress(
        "gpu",
        35,
        "Saturando GPU DirectX 12 (Warmup boost + 3 pasadas)...",
    );
    let gpu = run_gpu_wgpu_benchmark();

    on_progress(
        "ram",
        68,
        "Midiendo ancho de banda y latencia real de RAM...",
    );
    let (ram_bw_gbps, ram_latency_ns, ram_score) = run_ram_benchmark();

    on_progress(
        "ssd",
        85,
        "Midiendo SSD/NVMe físico (I/O directo sin caché RAM)...",
    );
    let (ssd_seq_read_mbps, ssd_seq_write_mbps, ssd_rand4k_mbps, ssd_score) =
        run_ssd_benchmark()?;

    let (overall_score, tier_label) =
        compute_overall_score(cpu_score, gpu.score, ram_score, ssd_score);

    let duration_secs = (total_start.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    let now = Local::now();
    let clean_note = note
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());

    let result = BenchmarkResult {
        id: format!("bench_{}", now.timestamp_millis()),
        timestamp: now.format("%Y-%m-%d %H:%M:%S").to_string(),
        note: clean_note,
        scoring_version: 3,
        cpu_single_score,
        cpu_multi_score,
        cpu_score,
        cpu_threads_used,
        gpu_available: gpu.available,
        gpu_score: gpu.score,
        gpu_name: gpu.name,
        gpu_backend: gpu.backend,
        gpu_gflops_est: gpu.gflops_est,
        gpu_vram_bw_gbps: gpu.vram_bw_gbps,
        gpu_peak_temp_c: gpu.peak_temp_c,
        gpu_error: gpu.error,
        ram_bw_gbps,
        ram_latency_ns,
        ram_score,
        ssd_seq_read_mbps,
        ssd_seq_write_mbps,
        ssd_rand4k_mbps,
        ssd_score,
        net_ping_ms: None,
        net_jitter_ms: None,
        net_score: 0,
        overall_score,
        tier_label,
        duration_secs,
    };

    let _ = save_benchmark_result(&result);
    on_progress("done", 100, "Benchmark de Hardware v3 completado.");
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_helper_rejects_outliers() {
        assert_eq!(median_f64(vec![100.0, 999.0, 102.0]), 102.0);
        assert_eq!(median_f64(vec![10.0, 20.0, 30.0, 40.0]), 25.0);
    }

    #[test]
    fn benchmark_overall_score_scales_with_tiers() {
        // Office weak CPU + weak GPU
        let (office_low, tier_office) = compute_overall_score(2500, 600, 2000, 800);
        assert_eq!(tier_office, "Oficina / Entrada");

        // Monster workstation CPU (i7-14700) + NVIDIA T400 -> Workstation, never Gaming
        let (workstation, tier_ws) = compute_overall_score(9500, 950, 4200, 2200);
        assert_eq!(tier_ws, "Workstation / Productividad (GPU básica)");

        // Entry gaming GPU (GTX 1650)
        let (_esports, tier_esports) = compute_overall_score(5200, 2600, 4500, 1800);
        assert_eq!(tier_esports, "Esports / Gaming 1080p Entrada");

        // Mid-range RTX 3060 / 4060
        let (mid, tier_mid) = compute_overall_score(6500, 7000, 5200, 2500);
        assert_eq!(tier_mid, "Gaming Competitivo (1080p)");

        // High-end RTX 4070 / RX 7800 XT
        let (_high_end, tier_he) = compute_overall_score(8200, 12500, 6800, 3200);
        assert_eq!(tier_he, "Gaming High-End (1440p)");

        // 9800X3D + RTX 3090 -> Entusiasta / 4K Extreme
        let (high, tier_high) = compute_overall_score(8500, 17500, 8200, 3800);
        assert_eq!(tier_high, "Entusiasta / 4K Extreme");

        assert!(office_low < workstation && mid < high);
    }

    #[test]
    fn cpu_kernel_is_deterministic() {
        let a = cpu_bench_kernel(42, 5_000);
        let b = cpu_bench_kernel(42, 5_000);
        assert!((a - b).abs() < 1e-12);
    }

    #[test]
    fn benchmark_history_roundtrip_and_legacy_compat() {
        let tmp = std::env::temp_dir().join("tunigpulse_bench_hist_v3_test.json");
        let _ = fs::remove_file(&tmp);
        let (overall, tier) = compute_overall_score(8500, 17500, 7800, 3200);
        let entry = BenchmarkResult {
            id: "bench_1".to_string(),
            timestamp: "2026-12-01 11:20:00".to_string(),
            note: Some("Test v3".to_string()),
            scoring_version: 3,
            cpu_single_score: 2600,
            cpu_multi_score: 7900,
            cpu_score: 8500,
            cpu_threads_used: 16,
            gpu_available: true,
            gpu_score: 17500,
            gpu_name: "NVIDIA GeForce RTX 3090".to_string(),
            gpu_backend: "DirectX 12".to_string(),
            gpu_gflops_est: 28500.0,
            gpu_vram_bw_gbps: 810.0,
            gpu_peak_temp_c: Some(71.0),
            gpu_error: None,
            ram_bw_gbps: 68.5,
            ram_latency_ns: 62.0,
            ram_score: 7800,
            ssd_seq_read_mbps: 4900.0,
            ssd_seq_write_mbps: 3800.0,
            ssd_rand4k_mbps: 75.0,
            ssd_score: 3200,
            net_ping_ms: None,
            net_jitter_ms: None,
            net_score: 0,
            overall_score: overall,
            tier_label: tier,
            duration_secs: 11.2,
        };
        save_benchmark_history_to(&tmp, &[entry]).unwrap();
        let loaded = load_benchmark_history_from(&tmp);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].scoring_version, 3);
        assert_eq!(loaded[0].ram_score, 7800);
        let _ = fs::remove_file(&tmp);
    }
}
