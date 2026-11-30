mod audit;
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
mod security;
mod thermals;
mod tweaks;
mod updater;

use commands::{
    activate_gaming_boost, apply_dns_provider, apply_tweak, backup_third_party_drivers,
    check_app_update, check_windows_update_drivers, create_restore_point, deactivate_gaming_boost,
    download_and_launch_update, flush_dns_cache, generate_support_report, get_admin_status,
    get_gaming_state, get_live_telemetry, get_network_audit, get_quick_radar_paths,
    get_security_center_state, get_system_audit, get_thermal_snapshot, get_tweaks, hide_to_tray,
    install_essential_apps, list_essential_apps, list_startup_items, list_winget_upgrades,
    move_to_recycle_bin, open_display_settings, open_external_url, open_power_settings,
    open_windows_optional_updates, ping_single_sample, relaunch_as_admin, remove_bloat_packages,
    reset_baseline, reveal_in_explorer, revert_all_rollbacks, revert_rollback_entry, run_cleanup,
    run_dism_cleanup, run_dns_benchmark, run_ping_jitter_test, run_windows_repair,
    run_winget_upgrade, scan_cleaner, scan_crash_doctor, scan_debloat, scan_installed_drivers,
    scan_space_radar, set_anti_reinstall_policy, set_ethernet_eee_tweak,
    set_network_throttling_tweak, toggle_startup_item, AppState,
};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};

fn focus_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
        .setup(|app| {
            let show_i = MenuItem::with_id(app, "show", "Abrir TunigPulse", true, None::<&str>)?;
            let gaming_i = MenuItem::with_id(app, "gaming", "Ir a Modo Juego", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_i = MenuItem::with_id(app, "quit", "Salir de TunigPulse", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &gaming_i, &sep, &quit_i])?;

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
                    "gaming" => {
                        focus_main_window(app);
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.emit("navigate-tab", "gaming");
                        }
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

            Ok(())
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
}
