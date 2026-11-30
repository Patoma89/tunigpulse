# TunigPulse v1.1.0

Hecho por **Patoma89** — Centro de diagnóstico, monitoreo térmico y optimización **Hardware-Aware** para Windows, construido con **Tauri v2 (Rust)** + **React + TypeScript + Tailwind CSS v4**.

* **Web oficial (GitHub Pages):** https://patoma89.github.io/tunigpulse/
* **Descargar v1.1.0:** [Releases (`TunigPulse_1.1.0_x64-setup.exe` y portable)](https://github.com/Patoma89/tunigpulse/releases/latest)

---

## Novedades v1.1.0

* **Pestaña dedicada `Mi Hardware` (PRO):** Motherboard, BIOS, Secure Boot, TPM 2.0, Socket, Caché L2/L3, mapa visual de slots de RAM con voltaje, GPUs, monitores, discos SMART y audio.
* **Pestaña `Temperaturas & Alertas`:** Lectura en vivo de GPU (`nvidia-smi` temp, fan, watts, clocks, VRAM), discos SMART y sensores ACPI / LibreHardwareMonitor WMI con historial y alertas configurables (sin drivers Ring0 invasivos).
* **Spec Card PNG rediseñada (`1280×760`):** Sin superposición de texto, 6 tarjetas detalladas, delta de mejora y selector de 5 skins integrado.
* **Barra lateral fija** + **Botón de actualización integrada** directo desde GitHub Releases.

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
