// shell/src/dock.rs: dock-specific settings for Material::REGULAR
fn dock_material() -> Material {
    let mut m = Material::REGULAR;
    m.inner_glow = 0.0; // a luz que sai pelo lado de baixo
    m.light_spill = 0.0; // o fundo de fora puxado para dentro da borda
    m.rim_base = 1.0; // o aro sem o lado aceso: uniforme
    m.shadow_tint = 0.0; // a sombra sem a cor da luz que passou
    m
}
