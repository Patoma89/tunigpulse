use crate::models::{
    AuditFinding, AuditSeverity, ChassisType, CpuArchClass, SystemProfile,
};

pub fn evaluate_audit(profile: &SystemProfile) -> (Vec<AuditFinding>, u8) {
    let mut findings: Vec<AuditFinding> = Vec::new();

    // 1. Hardware-Aware CPU Power Plan Check
    let plan_kind = profile.power_and_gaming.plan_kind.as_str();
    let is_balanced = plan_kind == "Balanced" || plan_kind == "AmdRyzenBalanced";
    let is_high_perf = plan_kind == "HighPerformance" || plan_kind == "UltimatePerformance";

    match profile.cpu.arch_class {
        CpuArchClass::AmdRyzenX3DDualCcd | CpuArchClass::AmdRyzenX3D | CpuArchClass::AmdRyzenModern => {
            let cpu_label = match profile.cpu.arch_class {
                CpuArchClass::AmdRyzenX3DDualCcd => "AMD Ryzen X3D Dual-CCD",
                CpuArchClass::AmdRyzenX3D => "AMD Ryzen X3D",
                _ => "AMD Ryzen (CPPC2)",
            };

            if is_balanced {
                findings.push(AuditFinding {
                    id: "power_plan_cpu".to_string(),
                    category: "Energía & CPU".to_string(),
                    severity: AuditSeverity::Optimal,
                    title: format!("Plan de energía óptimo ({})", profile.power_and_gaming.active_plan_name),
                    summary: format!(
                        "Tu {} está usando el plan Equilibrado correcto.",
                        cpu_label
                    ),
                    why_it_matters: "Los Ryzen modernos usan CPPC2 y Precision Boost 2: necesitan que los núcleos inactivos entren en reposo profundo (CC6) para transferir el presupuesto térmico y de voltaje a los núcleos activos en juegos. En modelos X3D dual-CCD además habilita el Core Parking.".to_string(),
                    hardware_context: format!("{} · Plan {}", profile.cpu.name, profile.power_and_gaming.active_plan_name),
                    recommended_action: "No cambiar a Alto/Máximo Rendimiento; mantener Equilibrado.".to_string(),
                    action_kind: None,
                });
            } else if is_high_perf {
                findings.push(AuditFinding {
                    id: "power_plan_cpu".to_string(),
                    category: "Energía & CPU".to_string(),
                    severity: AuditSeverity::Warning,
                    title: format!("Plan '{}' contraproducente en tu Ryzen", profile.power_and_gaming.active_plan_name),
                    summary: "Tenés un plan de Alto/Máximo Rendimiento que impide el reposo óptimo de núcleos y puede bajar tu boost en juegos.".to_string(),
                    why_it_matters: "Forzar el estado mínimo del procesador al 100% bloquea el Core Parking (crítico en X3D dual-CCD) y evita que el CPU duerma núcleos sin uso para alcanzar frecuencias boost más altas y menores temperaturas.".to_string(),
                    hardware_context: format!("{} ({})", profile.cpu.name, cpu_label),
                    recommended_action: "Cambiar el plan de energía de Windows a Equilibrado (Balanced).".to_string(),
                    action_kind: Some("open_power_settings".to_string()),
                });
            } else if plan_kind == "PowerSaver" {
                findings.push(AuditFinding {
                    id: "power_plan_cpu".to_string(),
                    category: "Energía & CPU".to_string(),
                    severity: AuditSeverity::Warning,
                    title: "Plan Economizador activo".to_string(),
                    summary: "El plan Economizador limita las frecuencias boost de tu procesador.".to_string(),
                    why_it_matters: "Reduce agresivamente los clocks del CPU causando caídas de FPS y tirones.".to_string(),
                    hardware_context: profile.cpu.name.clone(),
                    recommended_action: "Cambiar a Equilibrado para recuperar el rendimiento completo.".to_string(),
                    action_kind: Some("open_power_settings".to_string()),
                });
            }
        }
        CpuArchClass::IntelHybrid => {
            if is_balanced {
                findings.push(AuditFinding {
                    id: "power_plan_cpu".to_string(),
                    category: "Energía & CPU".to_string(),
                    severity: AuditSeverity::Optimal,
                    title: "Plan Equilibrado ideal para Intel Thread Director".to_string(),
                    summary: "Tu CPU híbrido (P-Cores + E-Cores) trabaja calibrado con el plan Equilibrado.".to_string(),
                    why_it_matters: "Intel Thread Director depende del plan Equilibrado para asignar juegos a los P-Cores y tareas de fondo a los E-Cores sin sobrecalentar ni desperdiciar boost.".to_string(),
                    hardware_context: profile.cpu.name.clone(),
                    recommended_action: "Mantener el plan Equilibrado.".to_string(),
                    action_kind: None,
                });
            } else if is_high_perf {
                findings.push(AuditFinding {
                    id: "power_plan_cpu".to_string(),
                    category: "Energía & CPU".to_string(),
                    severity: AuditSeverity::Warning,
                    title: format!("Plan '{}' puede alterar Intel Thread Director", profile.power_and_gaming.active_plan_name),
                    summary: "En procesadores Intel híbridos (12th+ / Core Ultra) el plan Equilibrado suele dar mejor estabilidad y temperaturas que Alto/Máximo Rendimiento.".to_string(),
                    why_it_matters: "Los planes legacy pueden interferir con el reparto inteligente entre P-Cores y E-Cores y mantener voltajes altos en reposo.".to_string(),
                    hardware_context: profile.cpu.name.clone(),
                    recommended_action: "Probar volver al plan Equilibrado de Windows.".to_string(),
                    action_kind: Some("open_power_settings".to_string()),
                });
            }
        }
        CpuArchClass::Standard => {
            if plan_kind == "PowerSaver" {
                findings.push(AuditFinding {
                    id: "power_plan_cpu".to_string(),
                    category: "Energía & CPU".to_string(),
                    severity: AuditSeverity::Warning,
                    title: "Plan Economizador activo".to_string(),
                    summary: "Tu PC está en modo Economizador, recortando el rendimiento del CPU.".to_string(),
                    why_it_matters: "Limita la frecuencia máxima del procesador incluso en tareas pesadas o juegos.".to_string(),
                    hardware_context: profile.cpu.name.clone(),
                    recommended_action: "Cambiar a Equilibrado o Alto Rendimiento según sea notebook o desktop.".to_string(),
                    action_kind: Some("open_power_settings".to_string()),
                });
            } else {
                findings.push(AuditFinding {
                    id: "power_plan_cpu".to_string(),
                    category: "Energía & CPU".to_string(),
                    severity: AuditSeverity::Optimal,
                    title: format!("Plan de energía activo: {}", profile.power_and_gaming.active_plan_name),
                    summary: "El plan de energía no está restringiendo tu procesador.".to_string(),
                    why_it_matters: "Permite que el CPU escale hasta su frecuencia turbo cuando se necesita.".to_string(),
                    hardware_context: profile.cpu.name.clone(),
                    recommended_action: "Sin cambios requeridos.".to_string(),
                    action_kind: None,
                });
            }
        }
    }

    // 1b. AMD Chipset & 3D V-Cache Check
    if matches!(
        profile.cpu.arch_class,
        CpuArchClass::AmdRyzenX3DDualCcd | CpuArchClass::AmdRyzenX3D | CpuArchClass::AmdRyzenModern
    ) {
        if profile.cpu.amd_chipset_driver_ok == Some(false) {
            findings.push(AuditFinding {
                id: "amd_chipset".to_string(),
                category: "Energía & CPU".to_string(),
                severity: AuditSeverity::Warning,
                title: "Drivers de Chipset AMD posiblemente faltantes".to_string(),
                summary: "No se detectaron los controladores clave de chipset AMD (`amdppm` / GPIO).".to_string(),
                why_it_matters: "Sin el driver oficial de chipset AMD, Windows usa perfiles genéricos que no aprovechan bien CPPC2 ni la gestión de energía de Ryzen.".to_string(),
                hardware_context: profile.cpu.name.clone(),
                recommended_action: "Descargar e instalar los AMD Chipset Drivers oficiales desde amd.com.".to_string(),
                action_kind: None,
            });
        }
        if profile.cpu.arch_class == CpuArchClass::AmdRyzenX3DDualCcd
            && profile.cpu.amd_3dvcache_service_running == Some(false)
        {
            findings.push(AuditFinding {
                id: "amd_3dvcache_svc".to_string(),
                category: "Energía & CPU".to_string(),
                severity: AuditSeverity::Critical,
                title: "Servicio AMD 3D V-Cache Optimizer detenido".to_string(),
                summary: "Tu Ryzen X3D de doble CCD necesita este servicio activo para aparcar los núcleos sin caché 3D al jugar.".to_string(),
                why_it_matters: "Sin este servicio junto a Game Bar y plan Equilibrado, los juegos usan ambos CCDs provocando latencia extra entre chiplets y hasta -20% FPS.".to_string(),
                hardware_context: profile.cpu.name.clone(),
                recommended_action: "Reinstalar AMD Chipset Drivers (incluye AMD 3D V-Cache Performance Optimizer).".to_string(),
                action_kind: None,
            });
        }
    }

    // 1c. Laptop Thermal Guard Notice
    if profile.os.chassis == ChassisType::Laptop {
        findings.push(AuditFinding {
            id: "laptop_guard".to_string(),
            category: "Hardware & Contexto".to_string(),
            severity: AuditSeverity::Info,
            title: "Perfil Notebook detectado (Guardia Térmica activa)".to_string(),
            summary: "TunigPulse bloqueó optimizaciones agresivas de PCIe/USB y Modern Standby para proteger tu batería y evitar thermal throttling.".to_string(),
            why_it_matters: "Desactivar ahorros de energía pensados para PC de escritorio en una notebook dispara el consumo de batería y eleva la temperatura en reposo.".to_string(),
            hardware_context: "Chassis: Laptop / Batería presente".to_string(),
            recommended_action: "Jugar siempre conectado al cargador original.".to_string(),
            action_kind: None,
        });
    }

    // 2. Monitor 60Hz Trap
    if !profile.monitors.is_empty() {
        let mut trapped = Vec::new();
        for mon in &profile.monitors {
            if mon.max_supported_hz >= 100 && mon.current_hz + 10 < mon.max_supported_hz {
                trapped.push(mon);
            }
        }
        if let Some(first) = trapped.first() {
            findings.push(AuditFinding {
                id: "monitor_60hz_trap".to_string(),
                category: "Pantalla & GPU".to_string(),
                severity: AuditSeverity::Critical,
                title: format!(
                    "Trampa de los {} Hz: tu monitor soporta {} Hz",
                    first.current_hz, first.max_supported_hz
                ),
                summary: format!(
                    "{} ({}x{}) está corriendo a {} Hz en Windows pudiendo ir a {} Hz.",
                    first.friendly_name, first.width, first.height, first.current_hz, first.max_supported_hz
                ),
                why_it_matters: "Incluso si un juego corre a 200 FPS, si Windows tiene la pantalla clavada en 60 Hz vas a ver y sentir solo 60 cuadros por segundo.".to_string(),
                hardware_context: format!("{} · {}x{}", first.friendly_name, first.width, first.height),
                recommended_action: format!("Abrir Configuración de Pantalla Avanzada y elegir {} Hz.", first.max_supported_hz),
                action_kind: Some("open_display_settings".to_string()),
            });
        } else {
            let best = profile
                .monitors
                .iter()
                .max_by_key(|m| m.current_hz)
                .unwrap();
            findings.push(AuditFinding {
                id: "monitor_hz_ok".to_string(),
                category: "Pantalla & GPU".to_string(),
                severity: AuditSeverity::Optimal,
                title: format!("Frecuencia de monitor al máximo ({} Hz)", best.current_hz),
                summary: "Tus monitores están configurados a la máxima tasa de refresco detectada para su resolución actual.".to_string(),
                why_it_matters: "Garantiza fluidez real en escritorio y juegos competitivos.".to_string(),
                hardware_context: format!("{} ({}x{} @ {} Hz)", best.friendly_name, best.width, best.height, best.current_hz),
                recommended_action: "Sin cambios requeridos.".to_string(),
                action_kind: None,
            });
        }
    }

    // 3. RAM XMP / EXPO Check
    if profile.ram.suspected_no_xmp {
        let target_hint = if profile.ram.rated_speed_mhz > profile.ram.configured_speed_mhz {
            format!(" (velocidad nominal detectada: {} MT/s)", profile.ram.rated_speed_mhz)
        } else {
            String::new()
        };
        findings.push(AuditFinding {
            id: "ram_no_xmp".to_string(),
            category: "Memoria RAM".to_string(),
            severity: AuditSeverity::Warning,
            title: format!(
                "RAM corriendo a {} MT/s (posible XMP/EXPO desactivado)",
                profile.ram.configured_speed_mhz
            ),
            summary: format!(
                "Tu {} ({:.0} GB) está operando a velocidad base JEDEC{}.",
                profile.ram.memory_type, profile.ram.total_gb, target_hint
            ),
            why_it_matters: "En Ryzen e Intel modernos, dejar la RAM en 2133/2400 MT/s limita el ancho de banda del Infinity Fabric y puede costar entre 10% y 25% de rendimiento en juegos CPU-dependientes.".to_string(),
            hardware_context: format!("{} · {} módulos · {} MT/s", profile.ram.memory_type, profile.ram.module_count, profile.ram.configured_speed_mhz),
            recommended_action: "Entrar a la BIOS/UEFI y activar el perfil XMP, DOCP o EXPO.".to_string(),
            action_kind: None,
        });
    } else if profile.ram.configured_speed_mhz > 0 {
        findings.push(AuditFinding {
            id: "ram_speed_ok".to_string(),
            category: "Memoria RAM".to_string(),
            severity: AuditSeverity::Optimal,
            title: format!(
                "Velocidad de RAM saludable ({} {} MT/s)",
                profile.ram.memory_type, profile.ram.configured_speed_mhz
            ),
            summary: format!(
                "{:.0} GB en {} corriendo a {} MT/s.",
                profile.ram.total_gb, profile.ram.channel_mode, profile.ram.configured_speed_mhz
            ),
            why_it_matters: "Buen ancho de banda de memoria reduce caídas de FPS mínimos (1% lows).".to_string(),
            hardware_context: format!("{} · {} módulos", profile.ram.channel_mode, profile.ram.module_count),
            recommended_action: "Sin cambios requeridos.".to_string(),
            action_kind: None,
        });
    }

    // 4. RAM Channel / Slot Placement
    if profile.ram.suspected_wrong_slots {
        let slots: Vec<String> = profile
            .ram
            .modules
            .iter()
            .map(|m| {
                let loc = m.device_locator.trim();
                let bank = m.bank_label.trim();
                if !bank.is_empty() && !bank.eq_ignore_ascii_case(loc) {
                    format!("{} ({})", loc, bank)
                } else {
                    loc.to_string()
                }
            })
            .collect();
        findings.push(AuditFinding {
            id: "ram_wrong_slots".to_string(),
            category: "Memoria RAM".to_string(),
            severity: AuditSeverity::Warning,
            title: "2 módulos de RAM en el mismo canal (Single-Channel)".to_string(),
            summary: format!(
                "Tus memorias figuran en slots contiguos ({}) en lugar de intercalados.",
                slots.join(" + ")
            ),
            why_it_matters: "Colocar 2 módulos en el mismo canal recorta el ancho de banda de memoria a la mitad y reduce los FPS hasta un 15-20%.".to_string(),
            hardware_context: format!("Slots detectados: {}", slots.join(", ")),
            recommended_action: "Con la PC apagada, mover un módulo para usar los slots recomendados por tu motherboard (normalmente A2 + B2).".to_string(),
            action_kind: None,
        });
    } else if profile.ram.module_count == 1 && profile.os.chassis == ChassisType::Desktop {
        findings.push(AuditFinding {
            id: "ram_single_stick".to_string(),
            category: "Memoria RAM".to_string(),
            severity: AuditSeverity::Warning,
            title: "RAM en Single-Channel (1 solo módulo)".to_string(),
            summary: "Tu PC de escritorio tiene un único módulo de RAM instalado.".to_string(),
            why_it_matters: "Un segundo módulo idéntico habilita Dual-Channel, duplicando el ancho de banda y mejorando mucho los 1% lows.".to_string(),
            hardware_context: format!("{:.0} GB {}", profile.ram.total_gb, profile.ram.memory_type),
            recommended_action: "Considerar sumar un segundo módulo de igual capacidad y frecuencia en el futuro.".to_string(),
            action_kind: None,
        });
    }

    // 5. Storage Health (SMART) & Free Space
    let mut disk_issue_found = false;
    for disk in &profile.disks {
        let is_ssd = disk.media_type.to_uppercase().contains("SSD")
            || disk.bus_type.eq_ignore_ascii_case("NVMe");
        let mounts_label = if disk.mount_points.is_empty() {
            "Sin letra".to_string()
        } else {
            disk.mount_points.join(", ")
        };

        let unhealthy = !disk.health_status.is_empty()
            && !disk.health_status.eq_ignore_ascii_case("Healthy")
            && !disk.health_status.eq_ignore_ascii_case("Unknown");

        if unhealthy || disk.wear_percent.unwrap_or(0) >= 85 || disk.temperature_c.unwrap_or(0) >= 70 {
            disk_issue_found = true;
            findings.push(AuditFinding {
                id: format!("disk_smart_{}", disk.model.to_lowercase().replace(' ', "_")),
                category: "Almacenamiento".to_string(),
                severity: AuditSeverity::Critical,
                title: format!("Alerta SMART en {} ({})", disk.model, mounts_label),
                summary: format!(
                    "Estado: {} · Desgaste: {}% · Temp: {}°C.",
                    disk.health_status,
                    disk.wear_percent.map(|w| w.to_string()).unwrap_or_else(|| "N/D".to_string()),
                    disk.temperature_c.map(|t| t.to_string()).unwrap_or_else(|| "N/D".to_string())
                ),
                why_it_matters: "Errores SMART, desgaste extremo o temperatura >= 70°C indican riesgo de pérdida de datos o thermal throttling del controlador SSD.".to_string(),
                hardware_context: format!("{} ({})", disk.model, disk.media_type),
                recommended_action: "Hacer backup de archivos importantes inmediatamente y revisar refrigeración del disco.".to_string(),
                action_kind: None,
            });
        }

        if is_ssd && disk.total_gb > 0.0 && !disk.mount_points.is_empty() {
            if disk.free_percent < 10.0 {
                disk_issue_found = true;
                findings.push(AuditFinding {
                    id: format!("disk_space_crit_{}", mounts_label),
                    category: "Almacenamiento".to_string(),
                    severity: AuditSeverity::Critical,
                    title: format!("Espacio crítico en SSD {} ({:.1}% libre)", mounts_label, disk.free_percent),
                    summary: format!(
                        "{} tiene solo {:.1} GB libres de {:.0} GB.",
                        disk.model, disk.free_gb, disk.total_gb
                    ),
                    why_it_matters: "Los SSD necesitan espacio libre para su caché SLC y nivelación de desgaste; por debajo del 10% sufren caídas severas de velocidad y tirones.".to_string(),
                    hardware_context: format!("{} · {}", disk.model, mounts_label),
                    recommended_action: "Liberar al menos hasta dejar 15% libre (idealmente > 25 GB).".to_string(),
                    action_kind: Some("goto_cleaner".to_string()),
                });
            } else if disk.free_percent < 15.0 {
                disk_issue_found = true;
                findings.push(AuditFinding {
                    id: format!("disk_space_warn_{}", mounts_label),
                    category: "Almacenamiento".to_string(),
                    severity: AuditSeverity::Warning,
                    title: format!("Poco espacio libre en SSD {} ({:.1}%)", mounts_label, disk.free_percent),
                    summary: format!("Quedan {:.1} GB libres en {}.", disk.free_gb, disk.model),
                    why_it_matters: "Conviene mantener 15% libre para evitar degradación de escritura en SSDs.".to_string(),
                    hardware_context: format!("{} · {}", disk.model, mounts_label),
                    recommended_action: "Hacer limpieza periódica o mover juegos pesados a otro disco.".to_string(),
                    action_kind: Some("goto_cleaner".to_string()),
                });
            }
        }
    }

    if !disk_issue_found && !profile.disks.is_empty() {
        findings.push(AuditFinding {
            id: "storage_ok".to_string(),
            category: "Almacenamiento".to_string(),
            severity: AuditSeverity::Optimal,
            title: "Discos saludables y con espacio adecuado".to_string(),
            summary: format!("{} unidades analizadas sin alertas SMART ni saturación de espacio.", profile.disks.len()),
            why_it_matters: "Mantiene tiempos de carga rápidos y protege la vida útil de los SSD.".to_string(),
            hardware_context: profile
                .disks
                .iter()
                .map(|d| format!("{} ({:.0}% libre)", d.model, d.free_percent))
                .collect::<Vec<_>>()
                .join(" · "),
            recommended_action: "Sin cambios requeridos.".to_string(),
            action_kind: None,
        });
    }

    // 6. Pagefile Placement Check
    if profile.power_and_gaming.pagefile_on_hdd_when_ssd_exists {
        findings.push(AuditFinding {
            id: "pagefile_on_hdd".to_string(),
            category: "Almacenamiento".to_string(),
            severity: AuditSeverity::Warning,
            title: "Archivo de paginación (pagefile.sys) ubicado en un HDD mecánico".to_string(),
            summary: format!(
                "Windows tiene memoria virtual en ({}) mientras tenés un SSD disponible.",
                profile.power_and_gaming.pagefile_locations.join(", ")
            ),
            why_it_matters: "Cuando un juego desborda RAM hacia el pagefile en un disco mecánico provoca freezes de varios segundos.".to_string(),
            hardware_context: profile.power_and_gaming.pagefile_locations.join(", "),
            recommended_action: "Mover el archivo de paginación administrado por el sistema al SSD principal.".to_string(),
            action_kind: None,
        });
    }

    // 7. Game Bar / Game Mode / GameDVR (Non-destructive)
    if profile.power_and_gaming.game_dvr_background_recording {
        findings.push(AuditFinding {
            id: "gamedvr_active".to_string(),
            category: "Gaming & Windows".to_string(),
            severity: AuditSeverity::Warning,
            title: "Grabación en segundo plano (GameDVR) activa".to_string(),
            summary: "La captura continua de Xbox GameDVR consume recursos de GPU/codificador mientras jugás.".to_string(),
            why_it_matters: "Desactivar solo GameDVR (sin desinstalar Game Bar, que es necesaria en Ryzen X3D y Game Pass) recupera fluidez sin romper nada.".to_string(),
            hardware_context: format!("Game Mode: {}", if profile.power_and_gaming.game_mode_enabled { "Activo" } else { "Inactivo" }),
            recommended_action: "Desactivar la grabación en segundo plano desde Optimización Smart (1 switch) o en Configuración de Windows → Juegos → Capturas.".to_string(),
            action_kind: Some("goto_tweaks".to_string()),
        });
    } else {
        findings.push(AuditFinding {
            id: "gamedvr_ok".to_string(),
            category: "Gaming & Windows".to_string(),
            severity: AuditSeverity::Optimal,
            title: "GameDVR desactivado (Game Bar preservada)".to_string(),
            summary: "No hay grabación continua en segundo plano quitándote FPS y Game Bar sigue intacta.".to_string(),
            why_it_matters: "Evita overhead del encoder sin romper Ryzen X3D Core Parking ni invitaciones de Xbox.".to_string(),
            hardware_context: format!("Game Mode: {}", if profile.power_and_gaming.game_mode_enabled { "Activo" } else { "Inactivo" }),
            recommended_action: "Sin cambios requeridos.".to_string(),
            action_kind: None,
        });
    }

    if !profile.power_and_gaming.game_mode_enabled {
        findings.push(AuditFinding {
            id: "game_mode_off".to_string(),
            category: "Gaming & Windows".to_string(),
            severity: AuditSeverity::Warning,
            title: "Modo Juego de Windows desactivado".to_string(),
            summary: "El Modo Juego está apagado; en CPUs modernas ayuda a priorizar el juego y evitar actualizaciones durante partidas.".to_string(),
            why_it_matters: "En Ryzen X3D dual-CCD e Intel Thread Director, el Modo Juego colabora con el scheduler del sistema.".to_string(),
            hardware_context: profile.cpu.name.clone(),
            recommended_action: "Activar Modo Juego desde Optimización Smart (1 switch).".to_string(),
            action_kind: Some("goto_tweaks".to_string()),
        });
    }

    // 8. ReBAR & VBS Info
    for gpu in &profile.gpus {
        if let Some(rebar) = gpu.rebar_enabled {
            if rebar {
                findings.push(AuditFinding {
                    id: format!("rebar_ok_{}", gpu.name),
                    category: "Pantalla & GPU".to_string(),
                    severity: AuditSeverity::Optimal,
                    title: format!("Resizable BAR activo en {}", gpu.name),
                    summary: "El CPU puede acceder a toda la VRAM de la placa de video de forma directa.".to_string(),
                    why_it_matters: "Mejora tiempos de carga de texturas y rinde +3% a +10% en juegos compatibles.".to_string(),
                    hardware_context: format!("{} ({:.0} GB VRAM)", gpu.name, gpu.vram_gb),
                    recommended_action: "Sin cambios requeridos.".to_string(),
                    action_kind: None,
                });
            } else if gpu.vram_gb >= 6.0 {
                findings.push(AuditFinding {
                    id: format!("rebar_off_{}", gpu.name),
                    category: "Pantalla & GPU".to_string(),
                    severity: AuditSeverity::Info,
                    title: format!("Resizable BAR / SAM posiblemente desactivado en {}", gpu.name),
                    summary: "La GPU reporta un rango BAR estándar (<= 512 MB).".to_string(),
                    why_it_matters: "En mothers y GPUs modernas (RTX 3000+ / RX 6000+ / Arc), activar Above 4G Decoding + ReBAR en BIOS suele dar FPS gratis.".to_string(),
                    hardware_context: format!("{} ({:.0} GB VRAM)", gpu.name, gpu.vram_gb),
                    recommended_action: "Verificar en BIOS si tu motherboard y GPU soportan Resizable BAR.".to_string(),
                    action_kind: None,
                });
            }
        }
    }

    if profile.power_and_gaming.vbs_enabled == Some(true) {
        findings.push(AuditFinding {
            id: "vbs_enabled".to_string(),
            category: "Seguridad & Rendimiento".to_string(),
            severity: AuditSeverity::Info,
            title: "Aislamiento de Núcleo (VBS / HVCI) activo".to_string(),
            summary: "Protección extra de seguridad activa; puede restar ~3-6% en juegos muy limitados por CPU.".to_string(),
            why_it_matters: "TunigPulse no desactiva seguridad automáticamente, pero te informa si buscás exprimir FPS en juegos competitivos (y algunos anti-cheats como Valorant/Faceit en ciertos setups requieren HVCI).".to_string(),
            hardware_context: "Windows Device Guard / VBS = Running".to_string(),
            recommended_action: "Dejarlo activo para máxima seguridad o evaluar según tus juegos/anti-cheat.".to_string(),
            action_kind: None,
        });
    }

    // Sort findings by severity: Critical -> Warning -> Info -> Optimal
    findings.sort_by_key(|f| match f.severity {
        AuditSeverity::Critical => 0,
        AuditSeverity::Warning => 1,
        AuditSeverity::Info => 2,
        AuditSeverity::Optimal => 3,
    });

    // Calculate deterministic Health Score (0..=100)
    let mut score: i32 = 100;
    for f in &findings {
        match f.severity {
            AuditSeverity::Critical => score -= 15,
            AuditSeverity::Warning => score -= 7,
            AuditSeverity::Info | AuditSeverity::Optimal => {}
        }
    }
    let health_score = score.clamp(0, 100) as u8;

    (findings, health_score)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::classify_cpu;
    use crate::models::{
        CpuProfile, CpuVendor, DiskInfo, GpuInfo, MonitorInfo, MotherboardProfile, OsProfile,
        PowerAndGamingConfig, RamModuleInfo, RamProfile, SystemProfile,
    };

    fn base_profile() -> SystemProfile {
        SystemProfile {
            scanned_at: "2026-11-30 12:00:00".to_string(),
            cpu: CpuProfile {
                name: "AMD Ryzen 7 9800X3D 8-Core Processor".to_string(),
                vendor: CpuVendor::Amd,
                arch_class: CpuArchClass::AmdRyzenX3D,
                physical_cores: 8,
                logical_cores: 16,
                base_clock_mhz: 4700,
                socket: "AM5".to_string(),
                l2_cache_kb: 8192,
                l3_cache_kb: 98304,
                virtualization_enabled: Some(true),
                amd_chipset_driver_ok: Some(true),
                amd_3dvcache_service_running: Some(true),
            },
            motherboard: MotherboardProfile {
                manufacturer: "ASUS".to_string(),
                product: "ROG STRIX B650E-F".to_string(),
                bios_vendor: "American Megatrends".to_string(),
                bios_version: "3057".to_string(),
                bios_date: "2025-10-01".to_string(),
                secure_boot_enabled: Some(true),
                tpm_present: Some(true),
            },
            ram: RamProfile {
                total_gb: 32.0,
                module_count: 2,
                total_slots: 4,
                memory_type: "DDR5".to_string(),
                configured_speed_mhz: 6000,
                rated_speed_mhz: 6000,
                channel_mode: "Dual-Channel".to_string(),
                suspected_wrong_slots: false,
                suspected_no_xmp: false,
                modules: vec![
                    RamModuleInfo {
                        manufacturer: "G.Skill".to_string(),
                        part_number: "F5-6000".to_string(),
                        capacity_gb: 16.0,
                        configured_speed_mhz: 6000,
                        rated_speed_mhz: 6000,
                        memory_type: "DDR5".to_string(),
                        device_locator: "DIMM_A2".to_string(),
                        bank_label: "BANK 1".to_string(),
                        voltage_mv: Some(1350),
                    },
                    RamModuleInfo {
                        manufacturer: "G.Skill".to_string(),
                        part_number: "F5-6000".to_string(),
                        capacity_gb: 16.0,
                        configured_speed_mhz: 6000,
                        rated_speed_mhz: 6000,
                        memory_type: "DDR5".to_string(),
                        device_locator: "DIMM_B2".to_string(),
                        bank_label: "BANK 3".to_string(),
                        voltage_mv: Some(1350),
                    },
                ],
            },
            gpus: vec![GpuInfo {
                name: "NVIDIA GeForce RTX 4080".to_string(),
                vram_gb: 16.0,
                driver_version: "566.14".to_string(),
                driver_date: "2025-11-01".to_string(),
                rebar_enabled: Some(true),
                pcie_link_info: None,
            }],
            disks: vec![DiskInfo {
                model: "Samsung 990 PRO 2TB".to_string(),
                media_type: "NVMe SSD".to_string(),
                bus_type: "NVMe".to_string(),
                mount_points: vec!["C:\\".to_string()],
                total_gb: 2000.0,
                free_gb: 900.0,
                free_percent: 45.0,
                health_status: "Healthy".to_string(),
                wear_percent: Some(2),
                temperature_c: Some(41),
                read_errors: Some(0),
                write_errors: Some(0),
                power_on_hours: Some(1240),
                temp_max_c: Some(54),
                start_stop_count: Some(420),
                smart_available: true,
            }],
            monitors: vec![MonitorInfo {
                device_name: "\\\\.\\DISPLAY1".to_string(),
                friendly_name: "LG UltraGear".to_string(),
                is_primary: true,
                width: 2560,
                height: 1440,
                current_hz: 240,
                max_supported_hz: 240,
            }],
            audio_devices: vec![],
            power_and_gaming: PowerAndGamingConfig {
                active_plan_guid: "381b4222-f694-41f0-9685-ff5bb260df2e".to_string(),
                active_plan_name: "Equilibrado".to_string(),
                plan_kind: "Balanced".to_string(),
                game_mode_enabled: true,
                game_dvr_background_recording: false,
                hags_enabled: Some(true),
                vbs_enabled: Some(false),
                pagefile_on_hdd_when_ssd_exists: false,
                pagefile_locations: vec!["C:\\pagefile.sys".to_string()],
                startup_app_count: 5,
            },
            os: OsProfile {
                os_name: "Windows".to_string(),
                os_version: "Windows 11 Pro".to_string(),
                build_number: "26100".to_string(),
                hostname: "GAMING-RIG".to_string(),
                uptime_hours: 3.5,
                chassis: ChassisType::Desktop,
                minidumps: vec![],
            },
        }
    }

    #[test]
    fn ryzen_9800x3d_ultimate_performance_warns() {
        let mut p = base_profile();
        p.power_and_gaming.plan_kind = "UltimatePerformance".to_string();
        p.power_and_gaming.active_plan_name = "Máximo rendimiento".to_string();
        let (findings, score) = evaluate_audit(&p);
        let f = findings.iter().find(|x| x.id == "power_plan_cpu").unwrap();
        assert_eq!(f.severity, AuditSeverity::Warning);
        assert!(score < 100);
    }

    #[test]
    fn ryzen_9800x3d_balanced_is_optimal() {
        let p = base_profile();
        let (findings, score) = evaluate_audit(&p);
        let f = findings.iter().find(|x| x.id == "power_plan_cpu").unwrap();
        assert_eq!(f.severity, AuditSeverity::Optimal);
        assert_eq!(score, 100);
    }

    #[test]
    fn intel_14700k_balanced_is_optimal() {
        let mut p = base_profile();
        let (vendor, arch) = classify_cpu("Intel(R) Core(TM) i7-14700K");
        assert_eq!(vendor, CpuVendor::Intel);
        assert_eq!(arch, CpuArchClass::IntelHybrid);
        p.cpu.name = "Intel(R) Core(TM) i7-14700K".to_string();
        p.cpu.vendor = vendor;
        p.cpu.arch_class = arch;
        let (findings, score) = evaluate_audit(&p);
        let f = findings.iter().find(|x| x.id == "power_plan_cpu").unwrap();
        assert_eq!(f.severity, AuditSeverity::Optimal);
        assert_eq!(score, 100);
    }

    #[test]
    fn monitor_144hz_at_60hz_is_critical() {
        let mut p = base_profile();
        p.monitors[0].current_hz = 60;
        p.monitors[0].max_supported_hz = 144;
        let (findings, _) = evaluate_audit(&p);
        let f = findings.iter().find(|x| x.id == "monitor_60hz_trap").unwrap();
        assert_eq!(f.severity, AuditSeverity::Critical);
        assert_eq!(f.action_kind.as_deref(), Some("open_display_settings"));
    }

    #[test]
    fn ddr4_at_2133_warns_no_xmp() {
        let mut p = base_profile();
        p.ram.memory_type = "DDR4".to_string();
        p.ram.configured_speed_mhz = 2133;
        p.ram.rated_speed_mhz = 3200;
        p.ram.suspected_no_xmp = true;
        let (findings, _) = evaluate_audit(&p);
        let f = findings.iter().find(|x| x.id == "ram_no_xmp").unwrap();
        assert_eq!(f.severity, AuditSeverity::Warning);
    }

    #[test]
    fn ram_wrong_slots_warns() {
        let mut p = base_profile();
        p.ram.suspected_wrong_slots = true;
        p.ram.channel_mode = "Single-Channel".to_string();
        p.ram.modules[0].device_locator = "DIMM_A1".to_string();
        p.ram.modules[1].device_locator = "DIMM_A2".to_string();
        let (findings, _) = evaluate_audit(&p);
        let f = findings.iter().find(|x| x.id == "ram_wrong_slots").unwrap();
        assert_eq!(f.severity, AuditSeverity::Warning);
    }

    #[test]
    fn ssd_low_free_space_is_critical() {
        let mut p = base_profile();
        p.disks[0].free_percent = 6.0;
        p.disks[0].free_gb = 120.0;
        let (findings, _) = evaluate_audit(&p);
        let f = findings
            .iter()
            .find(|x| x.id.starts_with("disk_space_crit_"))
            .unwrap();
        assert_eq!(f.severity, AuditSeverity::Critical);
    }
}
