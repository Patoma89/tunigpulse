# TunigPulse v2.0.3

Hecho por **Patoma89** — Centro de diagnóstico, monitoreo térmico y optimización **Hardware-Aware** para Windows, construido con **Tauri v2 (Rust)** + **React + TypeScript + Tailwind CSS v4**.

* **Web oficial (GitHub Pages):** https://patoma89.github.io/tunigpulse/
* **Descargar v2.0.3:** [Releases (`TunigPulse_2.0.3_x64-setup.exe` y portable)](https://github.com/Patoma89/tunigpulse/releases/latest)

---

## Novedades v2.0.3 (Rendimiento React & Code-Splitting)

* **Code-Splitting y Preload-on-Hover (`-44%` de JS inicial):** Bundle inicial reducido de `493.0 KB` a `275.9 KB` (`85.87 kB` gzip) con `React.lazy` para las 11 pestañas secundarias y 3 modales, más precarga al pasar el mouse o enfocar.
* **Telemetría en vivo aislada (`DashboardLiveSection`):** El polling cada `1.5s` solo corre en el Dashboard y no re-renderiza `Sidebar`, `AuditSection` ni otras pestañas.
* **Cero waterfalls, canvas/gráficos y listas optimizadas:** `Promise.all` en modales, guardas anti-solapamiento en `ThermalsView` y Monitor 30s de Red, `LiveGpuBenchPulse` en reposo sin bucle 60 FPS, `InteractiveChart` memoizado, `useDeferredValue` en Gaming, `content-visibility: auto` en listas largas y **0 warnings** en `cargo clippy --all-targets -- -D warnings`.

## Novedades v2.0.2 (Fix Crítico de Bloqueo al Abrir Enlaces + Caché Instantánea en Laboratorio Pro)

* **Fix de bloqueo infinito en pestañas al abrir enlaces externos:** Se reemplazó la apertura vía `PowerShell Start-Process` (que heredaba handles de pipes stdout/stderr al navegador y congelaba el hilo principal de IPC) por `ShellExecuteW` nativo de Win32 ejecutado de forma asíncrona, junto con corte inmediato en `run_powershell_with_timeout` antes de esperar `join` de pipes.
* **Caché instantánea en `Laboratorio Pro & BIOS`:** Cambiar entre pestañas ya no re-escanea desde cero cada vez (`cached_prolab` con invalidación automática al aplicar tweaks o usar **"Re-escanear Lab"**), y **Abrir / Descargar ZenTimings** ya no dispara un re-escaneo innecesario.

## Novedades v2.0.1 (Plan 0 a 100 Guiado + Switch Modo MSI PCIe + Fix ZenTimings)

* **Nueva sub-pestaña `Plan 0 a 100` en Laboratorio Pro & BIOS:** Audita en vivo las 6 fases completas (Punto de Restauración, Radar WHEA/nvlddmkm, BIOS/ReBAR/WPBT, Energía CPPC2/ASPM/USB, Gaming Flags + Game Pass + `cbdhsvc`, Debloater, Modo MSI PCIe, GPU/Streaming Lab, Almacenamiento Mixto y Red/ZenTimings/Benchmark) con barra de progreso y accesos directos a cada ajuste.
* **Switch 1-clic reversible para Modo MSI PCIe:** Permite activar/revertir `MSISupported` por dispositivo PCIe (GPU, NVMe, Red) con validación estricta de instancia `PCI\...` y rollback en `journal.json`.
* **Fix enlace oficial de ZenTimings:** Habilita `https://zentimings.com/` y `https://github.com/irusanov/ZenTimings` en la lista blanca de enlaces externos.

## Novedades v2.0.0 (Laboratorio Pro, Auditoría Forense & BIOS / ZenTimings)

* **Nueva pestaña Laboratorio Pro & BIOS** organizada en 3 sub-módulos (`Auditoría Forense`, `GPU & Streaming Lab`, `ZenTimings & BIOS Lab`) con trazabilidad completa en `journal.json`:
  * **Bloqueador oficial WPBT OEM sin entrar a BIOS:** Detecta servicios/binarios OEM (`AsusUpdateCheck`, `ArmouryCrateService`, `GCCService`, `MSI_Center_Service`) y permite activar `DisableWpbtExecution = 1` con rollback seguro.
  * **Radar de Estabilidad 7 días + Modo MSI PCIe + Topología USB:** Escanea `Microsoft-Windows-WHEA-Logger`, `nvlddmkm` / `Display` y `GamingServices` / `Xbox`, verifica `MSISupported` en GPU/NVMe/NIC PCIe y enumera controladoras USB xHCI.
  * **Almacenamiento Mixto (NVMe + SSD + HDD):** Control reversible de *spin-down* en discos mecánicos (`DISKIDLE = 0` en corriente AC), verificación de `TRIM NTFS` y control de `pagefile`.
  * **GPU & Streaming Single-PC Lab:** Detección y blindaje de **Meld Studio**, **OBS Studio** y software de display en coolers (**Thermalright TRCC**), telemetría `nvidia-smi` con alerta de consumo alto en reposo multimonitor, control reversible de **HAGS** con recomendación *hardware-aware*, chequeo de sondeo `GPU Power` en MSI Afterburner y guías de undervolt/sincronización para monitores sin VRR.
  * **Evaluador ZenTimings & BIOS Lab (cero drivers Ring0/WinRing0):** Analiza y guarda tu perfil exportado o ingresado (`MCLK/UCLK/FCLK`, `1:1` vs `1:2`, `VSOC > 1.30V`, estabilidad térmica de `tREFI`, combinación `MCR + PowerDown`) más checklist BIOS personalizado según motherboard/CPU/GPU/RAM.
* **Blindaje ampliado de utilidades y Game Pass:** Protege **Xbox / Game Pass**, **Calculadora**, **Bloc de notas** (sumando switch **Modo Edición `.ini`** para mostrar extensiones y carpetas ocultas) y **Herramienta de Recortes** (`cbdhsvc`).

## Novedades v1.3.5 (Fix Anuncios/Widgets Win11 24H2 + Feedback Inline)

* **Fix "Desactivar Anuncios del Menú Inicio y Widgets" en Windows 11 23H2/24H2:** Desactiva todas las claves de sugerencias patrocinadas (`ContentDeliveryManager` + `Start_IrisRecommendations`), intenta `TaskbarDa` y, si Windows bloquea esa clave por UCPD, aplica la política oficial `HKLM\SOFTWARE\Policies\Microsoft\Dsh\AllowNewsAndInterests` (como Administrador) con aviso claro en modo Estándar y rollback seguro.
* **Feedback por tarjeta en Optimización:** Los resultados y avisos se muestran directamente dentro de la tarjeta tocada sin tener que subir hasta arriba.

## Novedades v1.3.4 (Hardening, Watchdog CPU/NVMe & Pulido)

* **Timeouts seguros en PowerShell (`45s` / `120s`):** Drenaje concurrente de `stdout`/`stderr` y corte automático ante cuelgues de WMI o `winget` sin congelar la interfaz.
* **Watchdog térmico en bandeja ampliado:** Además de la GPU, vigila en segundo plano temperaturas críticas de **CPU** (Shared Memory) y **discos NVMe** (`IOCTL` nativo).
* **CSP estricta en WebView2 + Versión dinámica:** Política Content-Security-Policy activa en producción, versión leída desde el runtime de Tauri en barra lateral y Spec Card, formato `< 1 ms` para pings sub-milisegundo al router y **0 warnings** en `cargo clippy --all-targets`.

## Novedades v1.3.3 (Benchmark Hardware v3 + Multi-NVMe + Puente CPU)

* **Benchmark Engine v3 congelado (CPU + GPU DX12 + RAM + SSD):** Fórmula 100% enfocada en hardware sin ruido de red ni caché de disco (`GPU DX12 45% + CPU 30% + RAM 15% + SSD 10%`), warmup + mediana de 3 pasadas, **Win32 HighQoS** (desactiva EcoQoS + afinidad P-Core `#0`) y **Ranking de Mercado** calibrado.
* **Prueba real de Memoria RAM y SSD sin caché:** Mide ancho de banda de streaming en `192 MiB` (supera L3 X3D) + latencia por pointer-chase aleatorio en `128 MiB`, además de SSD directo con `FILE_FLAG_NO_BUFFERING`.
* **Temperaturas Multi-NVMe nativas (`IOCTL`):** Lectura directa de `\\.\PhysicalDrive0..15` (`StorageDeviceTemperatureProperty` + NVMe Health Log `49`), indexada por `device_id` con desambiguación automática para detectar todos tus discos incluso si son modelos idénticos.
* **Puente CPU cero-drivers + ACPI sin Admin:** Lee temperaturas CPU/GPU desde Shared Memory nativo de **MSI Afterburner**, **HWiNFO64** y **Core Temp** (sumado a LibreHardwareMonitor) sin instalar drivers Ring0 incompatibles con anti-cheats, más fallback ACPI no-Admin (`Win32_PerfFormattedData_Counters_ThermalZoneInformation`).

## Novedades v1.3.2 (Saturación DX12 + Updater sin Rate Limit)

* **Shader GPU DirectX 12 saturado:** Nuevo kernel FP32 FMA de 4 acumuladores (`64` FLOPs/iter, lotes de 16 dispatches en ALU y VRAM) que aprovecha GPUs de gama alta (ej. RTX 3090 / 4080) en lugar de quedar frenado por latencia de sincronización.
* **Ponderación exacta 100% y Tiers sin huecos:** `GPU 45% + CPU 40% (20% S / 20% M) + SSD 10% + Red 5%`, con umbrales continuos y guía responsiva integrada (sin recorte horizontal y separando fórmulas anteriores al comparar).
* **Actualizador sin límite de API GitHub:** Consulta primero `latest.json` en GitHub Pages CDN y fallback por redirección web de `/releases/latest`, evitando el error `API rate limit exceeded`.

## Novedades v1.3.1 (Calibración Benchmark)

* **Tiers GPU-Aware (Anti-cuello de botella):** Recalibra la ponderación del Benchmark Express (`GPU DX12 55%`, `CPU 30% S / 22% M`, `SSD 15%` priorizando escrituras reales, `Red 10%`) y exige GPU mínima para los Tiers Gaming, clasificando correctamente equipos con CPU muy potente y GPU básica/oficina como **`Productividad / Workstation (Limitado por GPU)`**.
* **Guía de puntajes integrada:** Cuadro explicativo dentro de **Benchmark Express** con los pesos de cada prueba y la tabla completa de Tiers marcando automáticamente en cuál cayó tu PC.

## Novedades v1.3.0 (Pro Upgrade)

* **Benchmark Express Nativo (DirectX 12 + CPU + SSD + Red):** Prueba completa en ~7–9s con compute shader GPU nativo en **DirectX 12** (`wgpu`, fallback Vulkan) libre de cap de VSync/Hz, CPU Single/Multi-Core, lectura/escritura/4K SSD y ping/jitter. Incluye **comparador Antes vs. Después**, historial local y opción de sumar el puntaje a la **Spec Card PNG**.
* **System Tray & Vigilancia en 2° Plano:** Menú rápido en bandeja (`Benchmark Express`, `Alternar Modo Juego`, `Audio Quick-Fix`), opción de minimizar a bandeja al cerrar (`X`) y **notificaciones nativas de Windows** ante temperaturas críticas.
* **Auto-Modo Juego + Audio Quick-Fix:** Watchdog configurable que detecta juegos en ejecución para activar/restaurar Modo Juego automáticamente, más reinicio 1-clic de `Audiosrv` / `AudioEndpointBuilder`.
* **AMD Radeon ADL + Gráficos Interactivos:** Lectura nativa de temperatura Edge, Hotspot, ventilador y relojes vía `atiadlxx.dll` (complementando NVIDIA NVML) y curvas interactivas con tooltip en Temperaturas y Monitor 30s de Red.
* **Salud S.M.A.R.T. Real & Radar de Procesos:** Vida útil (`%`), horas de uso y temp máxima histórica en discos, más Radar Top 5 CPU/RAM con cierre seguro de procesos no críticos.
* **Arranque Más Rápido, Modo Privacidad & Updater SHA-256:** Sonda nativa de monitores `user32.dll` (sin compilar C#), redacción de hostname/usuario/IP local en reportes Discord, verificación SHA-256 al descargar actualizaciones y cierre automático para instalar sin bloqueos.

## Novedades v1.2.1 (Hotfix de Precisión)

* **Detección real de Resizable BAR / SAM en GPUs >4 GB:** Sonda nativa vía `cfgmgr32.dll` que lee tanto `ResType_Mem` como `ResType_MemLarge` (64-bit), evitando falsos avisos en RTX 3060/4070/RX con ReBAR activado.
* **RAM Dual-Channel y XMP más precisos:** Reconoce mothers de 2 slots, numeración por canal (`DIMM 1 + DIMM 1` con `P0 CHANNEL A/B`) y controladores duales Intel (`MC0/MC1`), además de evitar avisos de XMP faltante en memorias JEDEC nativas.
* **GameDVR Windows 11:** Evalúa `HistoricalCaptureEnabled` y `AppCaptureEnabled` evitando falsos positivos cuando *"Grabar lo que ha pasado"* ya está apagado.
* **Crash Doctor & Drivers Pro refinados:** Filtra dispositivos fantasma PnP (`Code 24/45`), ignora drivers inbox `2006-*`, colapsa fechas simbólicas Intel INF (`1968-07-17`) y muestra versión legible NVIDIA (`621.14`).
* **Etiqueta `Info` + botón directo `Ir a Optimización` / `Ir a Limpieza`** en Auditoría, más guardas Admin consistentes en Red, Limpieza y Seguridad.

## Novedades v1.2.0

* **Auditoría de Drivers Pro (en `Doctor & Drivers`):** Inventario de GPU, Chipset, Red, Audio y Almacenamiento, búsqueda oficial WHQL en **Windows Update (`Microsoft.Update.Session`)**, links oficiales (NVIDIA / AMD / Intel / Realtek) y respaldo completo 1-clic con `pnputil /export-driver`.
* **Red & Latencia Pro:** Diagnóstico automático **Router (Gateway) vs. ISP**, input para pingear IP/dominio personalizado, **Monitor de Estabilidad en Vivo (30s)** con gráfico de jitter y packet loss, benchmark ampliado de **8 DNS** (incluyendo comparación con tu DNS actual de ISP/Router, Cloudflare Security `1.1.1.2`, OpenDNS y Control D) y toggle reversible de **Energy-Efficient Ethernet (EEE)** en Desktop.
* **Chequeo silencioso de actualizaciones:** Al abrir TunigPulse busca en segundo plano si hay nueva versión en GitHub Releases y marca discretamente el botón en la barra lateral sin popups molestos.
* **Kit PC Nueva (`winget`):** Sub-pestaña en Debloater para instalar apps esenciales (Discord, Steam, OBS Studio, 7-Zip, VLC, Visual C++ x64, ShareX, FanControl, LibreHardwareMonitor, Notepad++) de forma limpia.
* **Diagnóstico Discord ampliado:** Incluye automáticamente estado del adaptador de red/Gateway y resumen de drivers clave.

---

## Filosofía: Cero humo, cero romper Windows

1. **Hardware & Context-Aware Engine:** Fija plan **Equilibrado** en Ryzen CPPC2/X3D e Intel Híbridos, y bloquea tweaks de Desktop en Notebooks.
2. **Sin contradicciones destructivas:** Apaga GameDVR preservando Xbox Game Bar, conserva `Prefetch` en SSD, preserva los últimos 5 Minidumps BSOD y mantiene tokens de Discord/Spotify.
3. **100% Reversible:** Rollback Journal en `%APPDATA%\TunigPulse\journal.json` + Puntos de Restauración.

## Compilar desde código fuente

```powershell
npm.cmd install
npx.cmd tauri dev
npx.cmd tauri build --bundles nsis
```

## Licencia

[MIT](LICENSE) — Hecho por **Patoma89**
