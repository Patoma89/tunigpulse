use crate::network::ping_single_sample;
use crate::security::app_data_dir;
use crate::thermals::poll_gpu_quick;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fs::{self, OpenOptions};
use std::hint::black_box;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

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
    pub cpu_threads_used: usize,
    pub gpu_available: bool,
    pub gpu_score: u32,
    pub gpu_name: String,
    pub gpu_backend: String,
    pub gpu_gflops_est: f64,
    pub gpu_vram_bw_gbps: f64,
    pub gpu_peak_temp_c: Option<f64>,
    pub gpu_error: Option<String>,
    pub ssd_seq_read_mbps: f64,
    pub ssd_seq_write_mbps: f64,
    pub ssd_rand4k_mbps: f64,
    pub ssd_score: u32,
    pub net_ping_ms: Option<f64>,
    pub net_jitter_ms: Option<f64>,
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
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let f = ((x >> 32) as u32) as f64 * 0.000_000_001;
        acc = acc.mul_add(1.000_000_17, f + ((i & 7) as f64) * 0.000_001);
        if acc > 1.0e9 {
            acc *= 1.0e-6;
        }
    }
    black_box(acc + (x as f64) * 1.0e-18)
}

fn run_cpu_benchmark() -> (u32, u32, usize) {
    const BATCH_ITERS: u32 = 120_000;

    // 1. Single-Core (~1.0s)
    let _ = black_box(cpu_bench_kernel(1, 20_000));
    let sc_start = Instant::now();
    let mut sc_batches: u64 = 0;
    let mut sc_sink: f64 = 0.0;
    while sc_start.elapsed() < Duration::from_millis(1000) {
        sc_sink += cpu_bench_kernel(sc_batches.wrapping_add(7), BATCH_ITERS);
        sc_batches += 1;
    }
    let sc_secs = sc_start.elapsed().as_secs_f64().max(0.1);
    black_box(sc_sink);
    let sc_mops = (sc_batches as f64 * BATCH_ITERS as f64) / sc_secs / 1_000_000.0;
    let cpu_single_score = (sc_mops * 3.8).round().max(100.0) as u32;

    // 2. Multi-Core (~1.4s)
    let threads = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .max(1);
    let mc_duration = Duration::from_millis(1400);
    let mc_start = Instant::now();
    let mut handles = Vec::with_capacity(threads);

    for tid in 0..threads {
        handles.push(thread::spawn(move || {
            let t0 = Instant::now();
            let mut local_batches: u64 = 0;
            let mut sink: f64 = 0.0;
            while t0.elapsed() < mc_duration {
                sink += cpu_bench_kernel(
                    ((tid as u64) << 24) ^ local_batches.wrapping_add(13),
                    BATCH_ITERS,
                );
                local_batches += 1;
            }
            black_box(sink);
            local_batches
        }));
    }

    let total_batches: u64 = handles
        .into_iter()
        .map(|h| h.join().unwrap_or(0))
        .sum();
    let mc_secs = mc_start.elapsed().as_secs_f64().max(0.1);
    let mc_mops = (total_batches as f64 * BATCH_ITERS as f64) / mc_secs / 1_000_000.0;
    let cpu_multi_score = (mc_mops * 1.15).round().max(cpu_single_score as f64) as u32;

    (cpu_single_score, cpu_multi_score, threads)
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
                label: Some("TunigPulse GPU Express Bench"),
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

    // Pass A: Pure FP32 FMA ALU Compute (65,536 threads * 1024 iters * 64 FLOPs = 4.295 GFLOPs/dispatch)
    const ALU_GROUPS: u32 = 1024;
    const ALU_THREADS: u64 = (ALU_GROUPS as u64) * 64;
    const ALU_ITERS: u64 = 1024;
    const FLOPS_PER_DISPATCH: f64 = (ALU_THREADS as f64) * (ALU_ITERS as f64) * 64.0;

    let alu_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("alu_bench_shader"),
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
    let k1 = vec4<f32>(1.000013, 0.999987, 1.000007, 0.999993);
    let k2 = vec4<f32>(0.999991, 1.000009, 0.999997, 1.000003);
    let o1 = vec4<f32>(0.000031, 0.000019, 0.000023, 0.000011);
    let o2 = vec4<f32>(0.000017, 0.000029, 0.000013, 0.000037);
    for (var i: u32 = 0u; i < 1024u; i = i + 1u) {
        a = fma(a, k1, o1);
        b = fma(b, k2, o2);
        c = fma(c, k1, o2);
        d = fma(d, k2, o1);
        a = fma(a, b, o1);
        b = fma(b, c, o2);
        c = fma(c, d, o1);
        d = fma(d, a, o2);
    }
    buf[idx] = (a + b + c + d) * 0.0001;
}
"#,
        )),
    });

    let alu_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("alu_buf"),
        size: ALU_THREADS * 16, // 1 MiB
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

    // Warmup ALU pipeline
    {
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&alu_pipeline);
            pass.set_bind_group(0, &alu_bg, &[]);
            pass.dispatch_workgroups(ALU_GROUPS, 1, 1);
        }
        queue.submit(Some(enc.finish()));
        device.poll(wgpu::Maintain::Wait);
    }

    let alu_start = Instant::now();
    let mut alu_dispatches: u64 = 0;
    let mut temp_poll_counter = 0u32;
    while alu_start.elapsed() < Duration::from_millis(2200) {
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&alu_pipeline);
            pass.set_bind_group(0, &alu_bg, &[]);
            for _ in 0..16 {
                pass.dispatch_workgroups(ALU_GROUPS, 1, 1);
            }
        }
        queue.submit(Some(enc.finish()));
        device.poll(wgpu::Maintain::Wait);
        alu_dispatches += 16;
        temp_poll_counter += 1;
        if temp_poll_counter % 8 == 0 {
            if let Some(t) = poll_gpu_quick().map(|g| g.temp_c) {
                peak_temp_c = Some(peak_temp_c.map_or(t, |prev| prev.max(t)));
            }
        }
    }
    let alu_secs = alu_start.elapsed().as_secs_f64().max(0.05);
    let gflops_est = ((alu_dispatches as f64) * FLOPS_PER_DISPATCH / alu_secs / 1.0e9 * 10.0)
        .round()
        / 10.0;

    // Pass B: VRAM Bandwidth Compute (~16 MB src + ~16 MB dst = ~33.5 MB/pass)
    const BW_GROUPS_SAFE: u32 = 65_535;
    const BW_BYTES_PER_PASS: f64 = ((BW_GROUPS_SAFE as u64) * 64 * 4 * 2) as f64; // ~33.55 MB read+write

    let bw_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("vram_bw_shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(
            r#"
@group(0) @binding(0)
var<storage, read> src: array<f32>;
@group(0) @binding(1)
var<storage, read_write> dst: array<f32>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    dst[idx] = src[idx] * 1.0001 + 0.0001;
}
"#,
        )),
    });

    let bw_size = (BW_GROUPS_SAFE as u64) * 64 * 4;
    let src_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("bw_src"),
        size: bw_size,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let dst_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("bw_dst"),
        size: bw_size,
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

    // Warmup VRAM BW
    {
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&bw_pipeline);
            pass.set_bind_group(0, &bw_bg, &[]);
            pass.dispatch_workgroups(BW_GROUPS_SAFE, 1, 1);
        }
        queue.submit(Some(enc.finish()));
        device.poll(wgpu::Maintain::Wait);
    }

    let bw_start = Instant::now();
    let mut bw_passes: u64 = 0;
    while bw_start.elapsed() < Duration::from_millis(1200) {
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&bw_pipeline);
            pass.set_bind_group(0, &bw_bg, &[]);
            for _ in 0..16 {
                pass.dispatch_workgroups(BW_GROUPS_SAFE, 1, 1);
            }
        }
        queue.submit(Some(enc.finish()));
        device.poll(wgpu::Maintain::Wait);
        bw_passes += 16;
    }
    let bw_secs = bw_start.elapsed().as_secs_f64().max(0.05);
    let vram_bw_gbps = ((bw_passes as f64) * BW_BYTES_PER_PASS / bw_secs / 1.0e9 * 10.0).round()
        / 10.0;

    if let Some(t) = poll_gpu_quick().map(|g| g.temp_c) {
        peak_temp_c = Some(peak_temp_c.map_or(t, |prev| prev.max(t)));
    }

    let gpu_score = ((gflops_est * 0.40) + (vram_bw_gbps * 8.0))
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

fn run_ssd_benchmark() -> Result<(f64, f64, f64, u32), String> {
    let temp_path = std::env::temp_dir().join(format!(
        "tunigpulse_ssd_bench_{}_{}.tmp",
        std::process::id(),
        Local::now().timestamp_millis()
    ));
    let _guard = TempFileGuard(temp_path.clone());

    const TOTAL_MB: usize = 64;
    const CHUNK_BYTES: usize = 1024 * 1024;
    let mut write_buf = vec![0x5Au8; CHUNK_BYTES];
    for (i, b) in write_buf.iter_mut().enumerate() {
        *b = ((i.wrapping_mul(31)) & 0xFF) as u8;
    }

    // 1. Sequential Write + Flush
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .read(true)
        .truncate(true)
        .open(&temp_path)
        .map_err(|e| format!("No se pudo crear archivo temporal SSD: {}", e))?;

    let w_start = Instant::now();
    for _ in 0..TOTAL_MB {
        file.write_all(&write_buf)
            .map_err(|e| format!("Error escribiendo benchmark SSD: {}", e))?;
    }
    file.sync_all()
        .map_err(|e| format!("Error sincronizando escritura SSD: {}", e))?;
    let w_secs = w_start.elapsed().as_secs_f64().max(0.005);
    let seq_write_mbps = ((TOTAL_MB as f64) / w_secs * 10.0).round() / 10.0;

    // 2. Sequential Read
    let mut read_buf = vec![0u8; CHUNK_BYTES];
    file.seek(SeekFrom::Start(0))
        .map_err(|e| format!("Error seek lectura SSD: {}", e))?;
    let r_start = Instant::now();
    let mut checksum: u64 = 0;
    for _ in 0..TOTAL_MB {
        file.read_exact(&mut read_buf)
            .map_err(|e| format!("Error leyendo benchmark SSD: {}", e))?;
        checksum = checksum.wrapping_add(read_buf[0] as u64);
    }
    black_box(checksum);
    let r_secs = r_start.elapsed().as_secs_f64().max(0.005);
    let seq_read_mbps = ((TOTAL_MB as f64) / r_secs * 10.0).round() / 10.0;

    // 3. Random 4K Read (512 blocks across 64 MB)
    const RAND_OPS: usize = 512;
    let total_4k_blocks = (TOTAL_MB * CHUNK_BYTES) / 4096;
    let mut k_buf = [0u8; 4096];
    let mut rng: u64 = 0x1234_5678_9ABC_DEF0;
    let rand_start = Instant::now();
    let mut k_sum: u64 = 0;
    for _ in 0..RAND_OPS {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        let blk = (rng as usize) % total_4k_blocks;
        file.seek(SeekFrom::Start((blk * 4096) as u64))
            .map_err(|e| format!("Error seek 4K SSD: {}", e))?;
        file.read_exact(&mut k_buf)
            .map_err(|e| format!("Error lectura 4K SSD: {}", e))?;
        k_sum = k_sum.wrapping_add(k_buf[17] as u64);
    }
    black_box(k_sum);
    let rand_secs = rand_start.elapsed().as_secs_f64().max(0.001);
    let rand_mb = (RAND_OPS as f64 * 4096.0) / (1024.0 * 1024.0);
    let rand4k_mbps = ((rand_mb / rand_secs) * 10.0).round() / 10.0;

    let ssd_score = ((seq_read_mbps * 0.20) + (seq_write_mbps * 0.55) + (rand4k_mbps * 0.35))
        .round()
        .max(100.0) as u32;

    Ok((seq_read_mbps, seq_write_mbps, rand4k_mbps, ssd_score))
}

fn run_net_benchmark() -> (Option<f64>, Option<f64>, u32) {
    let mut samples: Vec<f64> = Vec::new();
    for _ in 0..4 {
        if let Ok(sample) = ping_single_sample("1.1.1.1".to_string()) {
            if let Some(rtt) = sample.rtt_ms {
                samples.push(rtt);
            }
        }
    }

    if samples.is_empty() {
        return (None, None, 0);
    }

    let avg_ping = ((samples.iter().sum::<f64>() / samples.len() as f64) * 10.0).round() / 10.0;
    let jitter = if samples.len() >= 2 {
        let diffs: f64 = samples.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        ((diffs / (samples.len() - 1) as f64) * 10.0).round() / 10.0
    } else {
        0.0
    };

    let penalty = (avg_ping * 6.0) + (jitter * 18.0);
    let net_score = (1000.0 - penalty).clamp(100.0, 1000.0).round() as u32;
    (Some(avg_ping), Some(jitter), net_score)
}

pub fn compute_overall_score(
    cpu_single: u32,
    cpu_multi: u32,
    gpu_score: u32,
    ssd_score: u32,
    net_score: u32,
) -> (u32, String) {
    // Exact 100% weight formula: CPU Single 20% + CPU Multi 20% + GPU DX12 45% + SSD 10% + Net 5%
    let cpu_component = (cpu_single as f64 * 0.20) + (cpu_multi as f64 * 0.20);
    let gpu_component = gpu_score as f64 * 0.45;
    let ssd_component = ssd_score as f64 * 0.10;
    let net_component = net_score as f64 * 0.05;

    let overall = (cpu_component + gpu_component + ssd_component + net_component)
        .round()
        .max(100.0) as u32;

    // Zero-gap continuous GPU-aware classification:
    // - Non-gaming GPUs (< 1,800 DX12 pts) are separated into Office vs Workstation
    // - Gaming GPUs (>= 1,800 DX12 pts) map contiguously across all Global Score intervals
    let tier = if gpu_score < 1_800 {
        if overall >= 2_000 {
            "Workstation / Productividad (GPU básica)"
        } else {
            "Oficina / Entrada"
        }
    } else if overall >= 8_500 {
        "Entusiasta / 4K Extreme"
    } else if overall >= 6_000 {
        "Gaming High-End (1440p)"
    } else if overall >= 3_500 {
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

    on_progress("cpu", 10, "Probando CPU (Single-Core & Multi-Core)...");
    let (cpu_single_score, cpu_multi_score, cpu_threads_used) = run_cpu_benchmark();

    on_progress("gpu", 35, "Ejecutando shader DirectX 12 & ancho de banda VRAM...");
    let gpu = run_gpu_wgpu_benchmark();

    on_progress("ssd", 72, "Midiendo lectura/escritura secuencial y 4K del disco...");
    let (ssd_seq_read_mbps, ssd_seq_write_mbps, ssd_rand4k_mbps, ssd_score) = run_ssd_benchmark()?;

    on_progress("net", 90, "Evaluando latencia y jitter hacia 1.1.1.1...");
    let (net_ping_ms, net_jitter_ms, net_score) = run_net_benchmark();

    let (overall_score, tier_label) = compute_overall_score(
        cpu_single_score,
        cpu_multi_score,
        gpu.score,
        ssd_score,
        net_score,
    );

    let duration_secs = (total_start.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    let now = Local::now();
    let clean_note = note
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());

    let result = BenchmarkResult {
        id: format!("bench_{}", now.timestamp_millis()),
        timestamp: now.format("%Y-%m-%d %H:%M:%S").to_string(),
        note: clean_note,
        scoring_version: 2,
        cpu_single_score,
        cpu_multi_score,
        cpu_threads_used,
        gpu_available: gpu.available,
        gpu_score: gpu.score,
        gpu_name: gpu.name,
        gpu_backend: gpu.backend,
        gpu_gflops_est: gpu.gflops_est,
        gpu_vram_bw_gbps: gpu.vram_bw_gbps,
        gpu_peak_temp_c: gpu.peak_temp_c,
        gpu_error: gpu.error,
        ssd_seq_read_mbps,
        ssd_seq_write_mbps,
        ssd_rand4k_mbps,
        ssd_score,
        net_ping_ms,
        net_jitter_ms,
        net_score,
        overall_score,
        tier_label,
        duration_secs,
    };

    let _ = save_benchmark_result(&result);
    on_progress("done", 100, "Benchmark Express completado.");
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn benchmark_overall_score_scales_with_tiers() {
        let (office_low, tier_office) = compute_overall_score(900, 1800, 600, 500, 400);
        assert_eq!(tier_office, "Oficina / Entrada");

        // Strong CPU (i7-14700) + entry GPU (T400) -> Workstation, NEVER Gaming Competitivo
        let (workstation, tier_ws) = compute_overall_score(2400, 8000, 1000, 2000, 950);
        assert_eq!(tier_ws, "Workstation / Productividad (GPU básica)");

        let (_esports, tier_esports) = compute_overall_score(1600, 4000, 2000, 1200, 800);
        assert_eq!(tier_esports, "Esports / Gaming 1080p Entrada");

        let (mid, tier_mid) = compute_overall_score(2000, 6000, 4500, 1800, 900);
        assert_eq!(tier_mid, "Gaming Competitivo (1080p)");

        let (_high_end, tier_he) = compute_overall_score(2200, 7500, 9500, 2200, 950);
        assert_eq!(tier_he, "Gaming High-End (1440p)");

        // 16-thread CPU + saturated RTX 3090 -> Entusiasta / 4K Extreme
        let (high, tier_high) = compute_overall_score(1700, 7000, 15000, 2500, 950);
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
    fn benchmark_history_roundtrip_temp_file() {
        let tmp = std::env::temp_dir().join("tunigpulse_bench_hist_test.json");
        let _ = fs::remove_file(&tmp);
        let (overall, tier) = compute_overall_score(2400, 8000, 4200, 2100, 900);
        let entry = BenchmarkResult {
            id: "bench_1".to_string(),
            timestamp: "2026-12-01 11:20:00".to_string(),
            note: Some("Test".to_string()),
            scoring_version: 2,
            cpu_single_score: 2400,
            cpu_multi_score: 8000,
            cpu_threads_used: 16,
            gpu_available: true,
            gpu_score: 4200,
            gpu_name: "RTX Test".to_string(),
            gpu_backend: "DirectX 12".to_string(),
            gpu_gflops_est: 3200.0,
            gpu_vram_bw_gbps: 140.0,
            gpu_peak_temp_c: Some(64.0),
            gpu_error: None,
            ssd_seq_read_mbps: 3400.0,
            ssd_seq_write_mbps: 2900.0,
            ssd_rand4k_mbps: 65.0,
            ssd_score: 3095,
            net_ping_ms: Some(14.2),
            net_jitter_ms: Some(1.1),
            net_score: 895,
            overall_score: overall,
            tier_label: tier,
            duration_secs: 8.4,
        };
        save_benchmark_history_to(&tmp, &[entry]).unwrap();
        let loaded = load_benchmark_history_from(&tmp);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].gpu_name, "RTX Test");
        let _ = fs::remove_file(&tmp);
    }
}
