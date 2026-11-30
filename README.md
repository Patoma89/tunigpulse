# TunigPulse v1.2.1

Hecho por **Patoma89** — Centro de diagnóstico, monitoreo térmico y optimización **Hardware-Aware** para Windows, construido con **Tauri v2 (Rust)** + **React + TypeScript + Tailwind CSS v4**.

* **Web oficial (GitHub Pages):** https://patoma89.github.io/tunigpulse/
* **Descargar v1.2.1:** [Releases (`TunigPulse_1.2.1_x64-setup.exe` y portable)](https://github.com/Patoma89/tunigpulse/releases/latest)

---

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
