# Clisse in Bız OS

Unmodified Rust modules from [AntiPedro/clisse, commit 5da9953](https://github.com/AntiPedro/clisse/tree/5da9953b0e11cad391851a642f03157055dd28a7).
Copyright (c) 2026 Kelvin Zhang. MIT, see LICENSE.

* optics.rs comes from crates/glisse-optics/src/lib.rs
* spring.rs, jelly.rs, press.rs, button.rs, switch.rs and slider.rs come from crates/glisse-core/src/ with their original names.

Linux Live compiles them into libglass.so. The Bız OS CPU adapter in
linux-live/clisse.rs samples X11 backdrops and returns RGBA pixels to GTK.
Clisse provides bezel refraction, dispersion, rim lighting, springs and contact
physics. Golden Gate still owns window geometry, the Genie effect and menu layout.
No wgpu runtime or display driver change is required.

GTK owns input, focus, accessibility and application values. The Rust button
model drives pointer and keyboard feedback. Switch and slider models supply
the moving thumb, inset track, fill and magnification geometry. GTK and Cairo
compose these layers in Bız OS windows. External programs draw their own UI.
