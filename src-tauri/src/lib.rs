mod audit;
mod benchmark;
mod cleaner;
mod commands;
mod debloat;
mod drivers;
mod gaming;
mod hardware;
mod maintenance;
mod models;
mod network;
mod powershell;
mod prolab;
mod security;
mod settings;
mod thermals;
mod tweaks;
mod updater;

use commands::{
    activate_gaming_boost, analyze_zentimings, apply_dns_provider, apply_tweak,
    backup_third_party_drivers, check_app_update, check_windows_update_drivers,
    clear_benchmark_history, clear_zentimings_analysis, create_restore_point,
    deactivate_gaming_boost, delete_benchmark_run, download_and_launch_update, flush_dns_cache,
    generate_support_report, get_admin_status, get_app_settings, get_benchmark_history,
    get_gaming_state, get_live_telemetry, get_network_audit, get_quick_radar_paths,
    get_security_center_state, get_system_audit, get_thermal_snapshot, get_tweaks, hide_to_tray,
    install_essential_apps, launch_zentimings, list_essential_apps, list_startup_items,
    list_winget_upgrades, move_to_recycle_bin, open_display_settings, open_external_url,
    open_power_settings, open_windows_optional_updates, ping_single_sample, relaunch_as_admin,
    remove_bloat_packages, reset_baseline, restart_audio_services, reveal_in_explorer,
    revert_all_rollbacks, revert_rollback_entry, run_cleanup, run_dism_cleanup, run_dns_benchmark,
    run_express_benchmark, run_ping_jitter_test, run_windows_repair, run_winget_upgrade,
    save_app_settings, scan_cleaner, scan_crash_doctor, scan_debloat, scan_installed_drivers,
    scan_pro_lab, scan_space_radar, set_anti_reinstall_policy, set_ethernet_eee_tweak,
    set_network_throttling_tweak, terminate_user_process, toggle_prolab_hags,
    toggle_prolab_hdd_spindown, toggle_prolab_ini_mode, toggle_prolab_pci_msi,
    toggle_prolab_wpbt_block, toggle_startup_item, AppState,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_notification::NotificationExt;

fn focus_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn spawn_background_watchdog(app_handle: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last_thermal_alert: Option<Instant> = None;
        let mut game_absent_ticks: u8 = 0;

        loop {
            tokio::time::sleep(Duration::from_secs(6)).await;
            let cfg = settings::load_settings();

            if cfg.background_thermal_alerts {
                let alert_cooldown_ok = last_thermal_alert
                    .map(|t| t.elapsed() >= Duration::from_secs(90))
                    .unwrap_or(true);
                if alert_cooldown_ok {
                    if let Ok(sensors) = tokio::task::spawn_blocking(thermals::poll_watchdog_temps).await {
                        if let Some((sensor, crit_c)) = sensors.into_iter().find_map(|s| {
                            let limit = match s.category.as_str() {
                                "GPU" => Some(cfg.gpu_crit_c),
                                "CPU" => Some(cfg.cpu_crit_c),
                                "Almacenamiento" => Some(cfg.ssd_crit_c),
                                _ => None,
                            }?;
                            (s.temp_c >= limit).then_some((s, limit))
                        }) {
                            last_thermal_alert = Some(Instant::now());
                            let _ = app_handle
                                .notification()
                                .builder()
                                .title(format!("TunigPulse · Alerta Térmica Crítica ({})", sensor.category))
                                .body(format!(
                                    "{} alcanzó {:.0}°C (umbral {:.0}°C). Revisá ventiladores/flujo de aire.",
                                    sensor.name, sensor.temp_c, crit_c
                                ))
                                .show();
                        }
                    }
                }
            }

            if cfg.auto_gaming_enabled {
                let watched = cfg.auto_gaming_exes.clone();
                let pause_wsearch = cfg.auto_gaming_pause_wsearch;
                let detected_game = tokio::task::spawn_blocking(move || {
                    gaming::detect_running_watched_game(&watched)
                })
                .await
                .ok()
                .flatten();

                let active_session = gaming::load_active_session();

                match (detected_game, active_session) {
                    (Some(game_exe), None) => {
                        game_absent_ticks = 0;
                        let game_label = game_exe.clone();
                        let res = tokio::task::spawn_blocking(move || {
                            let state = gaming::get_gaming_boost_state(None);
                            let exes: Vec<String> = state
                                .running_candidates
                                .into_iter()
                                .filter(|c| c.category != "Navegador")
                                .map(|c| c.exe_name)
                                .collect();
                            gaming::activate_gaming_boost_with_trigger(
                                exes,
                                pause_wsearch,
                                Some(game_label),
                            )
                        })
                        .await;

                        if let Ok(Ok(updated_state)) = res {
                            let _ = app_handle.emit("gaming-state-changed", &updated_state);
                            let _ = app_handle
                                .notification()
                                .builder()
                                .title("TunigPulse · Auto-Modo Juego activado")
                                .body(format!(
                                    "Se detectó {} en ejecución. Apps secundarias cerradas (~{:.0} MB libres).",
                                    game_exe,
                                    updated_state
                                        .active_session
                                        .as_ref()
                                        .map(|s| s.estimated_freed_mb)
                                        .unwrap_or(0.0)
                                ))
                                .show();
                        }
                    }
                    (Some(_), Some(_)) => {
                        game_absent_ticks = 0;
                    }
                    (None, Some(sess)) if sess.auto_triggered_by.is_some() => {
                        game_absent_ticks = game_absent_ticks.saturating_add(1);
                        if game_absent_ticks >= 2 {
                            game_absent_ticks = 0;
                            let res = tokio::task::spawn_blocking(|| {
                                gaming::deactivate_gaming_boost(false)
                            })
                            .await;
                            if let Ok(Ok(updated_state)) = res {
                                let _ = app_handle.emit("gaming-state-changed", &updated_state);
                                let _ = app_handle
                                    .notification()
                                    .builder()
                                    .title("TunigPulse · Auto-Modo Juego finalizado")
                                    .body("Juego cerrado. Servicios pausados restaurados automáticamente.")
                                    .show();
                            }
                        }
                    }
                    _ => {
                        game_absent_ticks = 0;
                    }
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let tray_notified = Arc::new(AtomicBool::new(false));

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .manage(AppState::new())
        .setup(|app| {
            let show_i = MenuItem::with_id(app, "show", "Abrir TunigPulse", true, None::<&str>)?;
            let bench_i =
                MenuItem::with_id(app, "benchmark", "Benchmark Express (DX12)", true, None::<&str>)?;
            let gaming_i =
                MenuItem::with_id(app, "toggle_gaming", "Alternar Modo Juego", true, None::<&str>)?;
            let audio_i =
                MenuItem::with_id(app, "audio_fix", "Audio Quick-Fix", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_i = MenuItem::with_id(app, "quit", "Salir de TunigPulse", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[&show_i, &bench_i, &gaming_i, &audio_i, &sep, &quit_i],
            )?;

            let mut builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("TunigPulse")
                .show_menu_on_left_click(false);
            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }

            builder
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => focus_main_window(app),
                    "benchmark" => {
                        focus_main_window(app);
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.emit("navigate-tab", "benchmark");
                        }
                    }
                    "toggle_gaming" => {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let active = gaming::load_active_session().is_some();
                            let res = tokio::task::spawn_blocking(move || {
                                if active {
                                    gaming::deactivate_gaming_boost(false)
                                } else {
                                    let state = gaming::get_gaming_boost_state(None);
                                    let exes: Vec<String> = state
                                        .running_candidates
                                        .into_iter()
                                        .filter(|c| c.category != "Navegador")
                                        .map(|c| c.exe_name)
                                        .collect();
                                    gaming::activate_gaming_boost(exes, true)
                                }
                            })
                            .await;
                            if let Ok(Ok(updated)) = res {
                                let _ = app_handle.emit("gaming-state-changed", &updated);
                                let title = if updated.is_active {
                                    "TunigPulse · Modo Juego activado"
                                } else {
                                    "TunigPulse · Modo Juego desactivado"
                                };
                                let _ = app_handle.notification().builder().title(title).show();
                            }
                        });
                    }
                    "audio_fix" => {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let res = tokio::task::spawn_blocking(gaming::restart_windows_audio_services).await;
                            let (title, body) = match res {
                                Ok(Ok(msg)) => ("TunigPulse · Audio Quick-Fix", msg),
                                Ok(Err(err)) => ("TunigPulse · Audio Quick-Fix", err),
                                Err(e) => ("TunigPulse · Error", e.to_string()),
                            };
                            let _ = app_handle
                                .notification()
                                .builder()
                                .title(title)
                                .body(body)
                                .show();
                        });
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        focus_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

            spawn_background_watchdog(app.handle().clone());

            Ok(())
        })
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let cfg = settings::load_settings();
                if cfg.minimize_to_tray_on_close {
                    api.prevent_close();
                    let _ = window.hide();
                    if !tray_notified.swap(true, Ordering::SeqCst) {
                        let _ = window
                            .app_handle()
                            .notification()
                            .builder()
                            .title("TunigPulse sigue en la bandeja")
                            .body("La vigilancia térmica y de Modo Juego continúa en segundo plano. Clic derecho en el ícono para salir.")
                            .show();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_system_audit,
            get_live_telemetry,
            generate_support_report,
            open_display_settings,
            open_power_settings,
            scan_cleaner,
            run_cleanup,
            run_dism_cleanup,
            scan_space_radar,
            reveal_in_explorer,
            move_to_recycle_bin,
            get_quick_radar_paths,
            get_tweaks,
            apply_tweak,
            get_gaming_state,
            activate_gaming_boost,
            deactivate_gaming_boost,
            list_startup_items,
            toggle_startup_item,
            get_security_center_state,
            revert_rollback_entry,
            revert_all_rollbacks,
            create_restore_point,
            get_network_audit,
            run_ping_jitter_test,
            run_dns_benchmark,
            apply_dns_provider,
            set_network_throttling_tweak,
            flush_dns_cache,
            scan_debloat,
            remove_bloat_packages,
            set_anti_reinstall_policy,
            list_winget_upgrades,
            run_winget_upgrade,
            get_admin_status,
            relaunch_as_admin,
            scan_crash_doctor,
            run_windows_repair,
            reset_baseline,
            hide_to_tray,
            get_thermal_snapshot,
            check_app_update,
            download_and_launch_update,
            open_external_url,
            scan_installed_drivers,
            check_windows_update_drivers,
            open_windows_optional_updates,
            backup_third_party_drivers,
            ping_single_sample,
            set_ethernet_eee_tweak,
            list_essential_apps,
            install_essential_apps,
            get_app_settings,
            save_app_settings,
            run_express_benchmark,
            get_benchmark_history,
            delete_benchmark_run,
            clear_benchmark_history,
            restart_audio_services,
            terminate_user_process,
            scan_pro_lab,
            toggle_prolab_wpbt_block,
            toggle_prolab_hdd_spindown,
            toggle_prolab_hags,
            toggle_prolab_ini_mode,
            analyze_zentimings,
            clear_zentimings_analysis,
            launch_zentimings,
            toggle_prolab_pci_msi,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TunigPulse application");
}

#[cfg(test)]
mod smoke_tests {
    use crate::audit::evaluate_audit;
    use crate::cleaner::scan_cleaner_targets;
    use crate::debloat::{list_winget_upgrades, scan_debloat_state};
    use crate::gaming::{get_gaming_boost_state, list_startup_items};
    use crate::hardware::collect_system_profile;
    use crate::maintenance::{is_running_as_admin, scan_crash_doctor};
    use crate::models::ChassisType;
    use crate::network::get_network_audit;
    use crate::thermals::read_thermal_snapshot;
    use crate::tweaks::get_tweaks_list;

    #[test]
    #[ignore]
    fn live_probe_smoke() {
        let profile = collect_system_profile().expect("live hardware probe should succeed");
        let (findings, score) = evaluate_audit(&profile);
        println!(
            "CPU: {} | RAM: {:.1}GB {} @ {} MT/s | GPU: {:?} | ReBAR: {:?} | Score: {} | Findings: {}",
            profile.cpu.name,
            profile.ram.total_gb,
            profile.ram.memory_type,
            profile.ram.configured_speed_mhz,
            profile.gpus.first().map(|g| format!("{} ({})", g.name, g.driver_version)),
            profile.gpus.first().and_then(|g| g.rebar_enabled),
            score,
            findings.len()
        );
        assert!(!profile.cpu.name.is_empty());
        assert!(!findings.is_empty());
    }

    #[test]
    #[ignore]
    fn live_cleaner_scan_smoke() {
        let summary = scan_cleaner_targets();
        println!(
            "Routine: {:.1} MB ({} targets) | Advanced: {:.1} MB ({} targets) | Steam Redists: {}",
            summary.total_routine_mb,
            summary.routine_targets.len(),
            summary.total_advanced_mb,
            summary.advanced_targets.len(),
            summary.steam_redists.len()
        );
        assert!(!summary.routine_targets.is_empty());
        assert!(!summary.advanced_targets.is_empty());
    }

    #[test]
    #[ignore]
    fn live_phase3_scan_smoke() {
        let profile = collect_system_profile().expect("hardware probe ok");
        let tweaks = get_tweaks_list(&profile);
        let boost = get_gaming_boost_state(None);
        let startup = list_startup_items();
        println!(
            "Tweaks: {} | Gaming candidates: {} | Startup items: {} | WSearch running: {}",
            tweaks.len(),
            boost.running_candidates.len(),
            startup.len(),
            boost.wsearch_running
        );
        assert_eq!(tweaks.len(), 8);
    }

    #[test]
    #[ignore]
    fn live_phase4_scan_smoke() {
        let net = get_network_audit().expect("network audit ok");
        let debloat = scan_debloat_state(ChassisType::Desktop).expect("debloat scan ok");
        let upgrades = list_winget_upgrades().unwrap_or_default();
        println!(
            "Primary Adapter: {:?} | VPNs: {} | Safe Bloat Installed: {} | OEM: {} | Winget Upgrades: {}",
            net.primary_adapter.as_ref().map(|a| format!("{} ({} Mbps)", a.name, a.link_speed_mbps)),
            net.active_vpn_names.len(),
            debloat.safe_items.iter().filter(|i| i.installed).count(),
            debloat.oem_items.len(),
            upgrades.len()
        );
        assert!(!debloat.safe_items.is_empty());
    }

    #[test]
    #[ignore]
    fn live_phase5_scan_smoke() {
        let admin = is_running_as_admin();
        let report = scan_crash_doctor().expect("crash doctor scan ok");
        println!(
            "Admin: {} | Stability: {} | TDR: {} | WHEA: {} | KernelPower: {} | AppCrashes: {} | BrokenDevs: {}",
            admin,
            report.stability_status,
            report.gpu_tdr_count,
            report.whea_count,
            report.kernel_power_count,
            report.app_crash_count,
            report.broken_devices.len()
        );
        assert!(!report.stability_status.is_empty());
    }

    #[test]
    #[ignore]
    fn live_v110_probe_smoke() {
        let profile = collect_system_profile().expect("v1.1.0 hardware probe ok");
        let thermals = read_thermal_snapshot(true);
        println!(
            "Board: {} {} | BIOS: {} | Slots: {} | Audio: {} | Thermal sensors: {}",
            profile.motherboard.manufacturer,
            profile.motherboard.product,
            profile.motherboard.bios_version,
            profile.ram.total_slots,
            profile.audio_devices.len(),
            thermals.sensors.len()
        );
        assert!(!profile.motherboard.product.is_empty());
    }

    #[test]
    #[ignore]
    fn live_v120_probe_smoke() {
        let drv = crate::drivers::scan_installed_key_drivers().expect("drivers scan ok");
        let net = get_network_audit().expect("network audit v1.2 ok");
        let ess = crate::debloat::list_essential_apps();
        println!(
            "Drivers scanned: {} (outdated: {}, aging: {}) | Gateway: {:?} | EEE: {:?} | Essential Apps: {}",
            drv.total_scanned,
            drv.outdated_count,
            drv.aging_count,
            net.default_gateway_ip,
            net.eee_enabled,
            ess.len()
        );
        assert!(drv
            .drivers
            .iter()
            .all(|d| !(d.provider.to_lowercase().contains("microsoft") && d.driver_date.starts_with("2006-"))));
        assert_eq!(ess.len(), 10);
    }

    #[test]
    #[ignore]
    fn live_v130_probe_smoke() {
        let monitors = crate::hardware::enumerate_monitors_native();
        println!("Native Monitors ({}): {:?}", monitors.len(), monitors);
        assert!(!monitors.is_empty());
        assert!(monitors.iter().all(|m| m.width > 0 && m.height > 0 && m.current_hz > 0));

        let res = crate::benchmark::run_express_benchmark(
            Some("v1.3.0 Smoke Test".to_string()),
            |stage, pct, msg| {
                println!("[{}% - {}] {}", pct, stage, msg);
            },
        )
        .expect("express benchmark should succeed");

        println!(
            "BENCHMARK v3 -> Overall: {} ({}) | CPU: {} (S:{} M:{}, {}T) | GPU: {} [{}] {} ({:.1} GFLOPS, {:.1} GB/s, Peak {:?}C) | RAM: {} ({:.1} GB/s, {:.1} ns) | SSD: {} (R/W/4K: {:.0}/{:.0}/{:.1} MB/s) | Duration: {:.1}s",
            res.overall_score,
            res.tier_label,
            res.cpu_score,
            res.cpu_single_score,
            res.cpu_multi_score,
            res.cpu_threads_used,
            res.gpu_name,
            res.gpu_backend,
            res.gpu_score,
            res.gpu_gflops_est,
            res.gpu_vram_bw_gbps,
            res.gpu_peak_temp_c,
            res.ram_score,
            res.ram_bw_gbps,
            res.ram_latency_ns,
            res.ssd_score,
            res.ssd_seq_read_mbps,
            res.ssd_seq_write_mbps,
            res.ssd_rand4k_mbps,
            res.duration_secs
        );
        assert!(res.cpu_score > 0 && res.cpu_single_score > 0 && res.cpu_multi_score > 0);
        assert!(res.gpu_available && res.gpu_score > 0);
        assert!(res.ram_score > 0 && res.ram_bw_gbps > 0.0 && res.ram_latency_ns > 0.0);
        assert!(res.ssd_seq_read_mbps > 0.0 && res.ssd_seq_write_mbps > 0.0);

        // Clean up smoke entry from bench_history.json
        let _ = crate::benchmark::delete_benchmark_run(&res.id);
    }

    #[test]
    #[ignore]
    fn live_v133_consistency_smoke() {
        let mut runs = Vec::new();
        for i in 1..=3 {
            if i > 1 {
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
            let res = crate::benchmark::run_express_benchmark(
                Some(format!("Consistency #{}", i)),
                |_, _, _| {},
            )
            .expect("consistency benchmark run should succeed");
            println!(
                "RUN #{} -> Overall: {} ({}) | CPU: {} (S:{} M:{}) | GPU: {} ({:.1} GFLOPS, {:.1} GB/s) | RAM: {} ({:.1} GB/s, {:.1} ns) | SSD: {} (R:{:.0} W:{:.0} 4K:{:.1} MB/s) | {:.1}s",
                i,
                res.overall_score,
                res.tier_label,
                res.cpu_score,
                res.cpu_single_score,
                res.cpu_multi_score,
                res.gpu_score,
                res.gpu_gflops_est,
                res.gpu_vram_bw_gbps,
                res.ram_score,
                res.ram_bw_gbps,
                res.ram_latency_ns,
                res.ssd_score,
                res.ssd_seq_read_mbps,
                res.ssd_seq_write_mbps,
                res.ssd_rand4k_mbps,
                res.duration_secs
            );
            runs.push(res);
        }

        for r in &runs {
            let _ = crate::benchmark::delete_benchmark_run(&r.id);
        }

        let calc_spread = |vals: Vec<u32>| -> (f64, u32, u32) {
            let min_v = *vals.iter().min().unwrap();
            let max_v = *vals.iter().max().unwrap();
            let pct = ((max_v - min_v) as f64 / (min_v.max(1) as f64)) * 100.0;
            (pct, min_v, max_v)
        };

        let (cpu_sp, cpu_min, cpu_max) = calc_spread(runs.iter().map(|r| r.cpu_score).collect());
        let (gpu_sp, gpu_min, gpu_max) = calc_spread(runs.iter().map(|r| r.gpu_score).collect());
        let (ram_sp, ram_min, ram_max) = calc_spread(runs.iter().map(|r| r.ram_score).collect());
        let (ssd_sp, ssd_min, ssd_max) = calc_spread(runs.iter().map(|r| r.ssd_score).collect());
        let (ov_sp, ov_min, ov_max) = calc_spread(runs.iter().map(|r| r.overall_score).collect());

        println!(
            "SPREADS -> CPU: {:.2}% ({}-{}) | GPU: {:.2}% ({}-{}) | RAM: {:.2}% ({}-{}) | SSD: {:.2}% ({}-{}) | OVERALL: {:.2}% ({}-{})",
            cpu_sp, cpu_min, cpu_max,
            gpu_sp, gpu_min, gpu_max,
            ram_sp, ram_min, ram_max,
            ssd_sp, ssd_min, ssd_max,
            ov_sp, ov_min, ov_max
        );
        assert!(ov_sp < 12.0, "Overall spread too high: {:.2}%", ov_sp);
    }

    #[test]
    #[ignore]
    fn live_v133_thermals_smoke() {
        let snap = crate::thermals::read_thermal_snapshot(true);
        println!(
            "THERMALS -> sampled_at={} has_direct_cpu={} lhm_detected={} count={}",
            snap.sampled_at,
            snap.has_direct_cpu_sensor,
            snap.lhm_detected,
            snap.sensors.len()
        );
        for s in &snap.sensors {
            println!(
                "  [{}] {} | {} | {} -> {:.1}°C | {:?}",
                s.id, s.category, s.source, s.name, s.temp_c, s.detail
            );
        }
        assert!(
            !snap.sensors.is_empty(),
            "Expected at least 1 thermal sensor on Windows host"
        );
    }

    #[test]
    #[ignore]
    fn live_prolab_smoke() {
        let profile = collect_system_profile().expect("live profile should succeed");
        let is_admin = is_running_as_admin();
        let report = crate::prolab::scan_pro_lab(&profile, is_admin);
        println!(
            "PROLAB -> admin={} roadmap={}% ({} steps) wpbt_off={} oem_injectors={} whea7d={} msi_devs={} disks={}/{}/{} trim={:?} usb={} clip_ok={} gp_ok={}",
            report.is_admin,
            report.roadmap_score_percent,
            report.roadmap_steps.len(),
            report.wpbt.disable_wpbt_execution,
            report.wpbt.detected_oem_injectors.len(),
            report.stability.whea_error_count,
            report.msi_devices.len(),
            report.storage.nvme_count,
            report.storage.sata_ssd_count,
            report.storage.hdd_count,
            report.storage.trim_enabled,
            report.usb_controllers.len(),
            report.utility_guards.clipboard_service_ok,
            report.utility_guards.game_pass_services_ok
        );
        assert!(!report.scanned_at.is_empty());
        assert!(!report.bios_ram.bios_checklist.is_empty());
        assert_eq!(report.roadmap_steps.len(), 10);
    }
}
