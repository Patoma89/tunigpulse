# TunigPulse v1.0.0

Centro de diagnóstico, limpieza segura y optimización **Hardware-Aware** para Windows, construido con **Tauri v2 (Rust)** + **React + TypeScript + Tailwind CSS v4**.

* **Web oficial (GitHub Pages):** https://patoma89.github.io/tunigpulse/
* **Descargar v1.0.0:** [Releases (`TunigPulse_1.0.0_x64-setup.exe` y portable)](https://github.com/Patoma89/tunigpulse/releases/latest)

---

## Filosofía: Cero humo, cero romper Windows

1. **Hardware & Context-Aware Engine:**
   * En **AMD Ryzen (CPPC2 / X3D)** e **Intel Híbridos (Thread Director)** recomienda y fija el plan **Equilibrado**, evitando planes de "Alto/Máximo Rendimiento" que arruinan el Core Parking y bajan las frecuencias boost.
   * Detecta automáticamente **Notebooks vs. Desktop** para bloquear tweaks que drenarían batería o causarían thermal throttling (USB Selective Suspend, PCIe ASPM, Hibernación).
2. **Sin contradicciones destructivas:**
   * Desactiva **GameDVR** (grabación en segundo plano) **sin desinstalar Xbox Game Bar** (clave para Ryzen X3D dual-CCD y Game Pass).
   * Limpieza en 2 niveles: mantiene **Prefetch** intacto en SSD, preserva los últimos **5 Minidumps BSOD**, conserva `Local Storage` / tokens en Discord/Spotify (anti-logout) y separa el reset de Shaders GPU.
   * No toca **TCP Auto-Tuning** (los juegos y Discord usan UDP).
3. **100% Reversible:**
   * Cada cambio guarda su valor previo exacto en `%APPDATA%\TunigPulse\journal.json` para revertirse en 1 clic, más creación de Puntos de Restauración.

---

## Los 8 Módulos

1. **Resumen & Diagnóstico:** Telemetría en vivo, detector de errores de armado (Trampa 60 Hz, RAM sin XMP/EXPO, Single-Channel por slot contiguo, ReBAR, salud SMART, `pagefile.sys`), Spec Card PNG (`1200x630`) y Reporte de Soporte para Discord.
2. **Limpieza & Espacio:** Nivel 1 seguro, Nivel 2 correctivo (Shaders GPU, Steam `_CommonRedist`, DISM Cleanup) y **Radar de Gigas** (Mini-WizTree con envío seguro a Papelera).
3. **Optimización Smart:** 8 ajustes reales adaptados al hardware con rollback individual.
4. **Modo Juego & Inicio:** Pre-Game Boost temporal con **Watchdog anti-corte de luz** y lista blanca intocable (`Discord`, `OBS`, `WebView2`, periféricos, anti-cheats) + Gestor de Inicio sincronizado con `StartupApproved`.
5. **Red & Latencia:** Auditoría física (trampa 100 Mbps, Wi-Fi 2.4 GHz, Guardia VPN), Ping & Jitter a nodos de Sudamérica, DNS Benchmark reversible y `NetworkThrottlingIndex`.
6. **Debloater Quirúrgico & `winget`:** Lista Roja protegida (`Store`, `winget`, `WebView2`, `Xbox Core`, codecs), guardia OneDrive, detector OEM/Antivirus y actualizador silencioso `winget`.
7. **Doctor & Reparación:** Detector de crashes de los últimos 14 días (`GPU TDR 4101`, `WHEA`, `Kernel-Power 41`, crashes de juegos, errores PnP) + `DISM CheckHealth/RestoreHealth` y `SFC /scannow`.
8. **Centro de Seguridad:** Rollback Journal transaccional, Puntos de Restauración y reinicio de línea base *Antes vs. Después*.

### Extras v1.0.0
* **5 Skins intercambiables en vivo** (`Pulse Cyan`, `Crimson ROG`, `Neon Matrix`, `Discord Blurple`, `Stealth OLED`) sincronizadas con la Spec Card PNG.
* **Guardia UAC Administrador** + **System Tray** (bandeja de Windows).

---

## Compilar desde código fuente

Requisitos en Windows: **Node.js 20+**, **Rust MSVC (`rustup`)** y **Visual Studio 2022 C++ Build Tools**.

```powershell
npm.cmd install
npx.cmd tauri dev
```

Para generar el ejecutable Release y el instalador NSIS:

```powershell
npx.cmd tauri build --bundles nsis
```

## Licencia

[MIT](LICENSE)
