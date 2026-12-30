pub fn spring_cru(t_sec: f32, response: f32, damping: f32) -> f32 {
    if t_sec <= 0.0 {
        return 0.0;
    }
    let w = 2.0 * std::f32::consts::PI / response;
    if damping >= 1.0 {
        return 1.0 - (1.0 + w * t_sec) * (-w * t_sec).exp(); // crítica: sem passar do ponto
    }
    let wd = w * (1.0 - damping * damping).sqrt();
    1.0 - (-damping * w * t_sec).exp() * ((wd * t_sec).cos() + damping * w / wd * (wd * t_sec).sin())
}
fn mag_falloff(d: f32) -> f32 {
    let d = d.abs().min(1.0);
    1.0 - 3.0 * d * d + 2.0 * d * d * d
}
