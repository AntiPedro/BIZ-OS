fn overview_targets(frames: &[RECT], area: RectF, preferred_gap: f32) -> Vec<RectF> {
    struct Row<'a> {
        windows: &'a [usize],
        width: f32,
        height: f32,
    }

    let n = frames.len();
    if n == 0 {
        return Vec::new();
    }
    let width = (area.right - area.left).max(1.0);
    let height = (area.bottom - area.top).max(1.0);
    let frame_width = |i: usize| (frames[i].right - frames[i].left).max(1) as f32;
    let frame_height = |i: usize| (frames[i].bottom - frames[i].top).max(1) as f32;
    let mut order: Vec<_> = (0..n).collect();
    order.sort_by_key(|&i| i64::from(frames[i].top) + i64::from(frames[i].bottom));

    let mut best_rows = Vec::new();
    let mut best_scale = 0.0;
    let mut best_gap = 0.0;
    for row_count in 1..=n {
        let columns = n.div_ceil(row_count);
        let gap = preferred_gap
            .min(width * 0.45 / columns.saturating_sub(1).max(1) as f32)
            .min(height * 0.45 / row_count.saturating_sub(1).max(1) as f32);
        let mut remaining = order.as_slice();
        let rows: Vec<_> = (0..row_count)
            .map(|row| {
                let count = n / row_count + usize::from(row < n % row_count);
                let (windows, rest) = remaining.split_at(count);
                remaining = rest;
                Row {
                    windows,
                    width: windows.iter().map(|&i| frame_width(i)).sum(),
                    height: windows.iter().map(|&i| frame_height(i)).fold(0.0, f32::max),
                }
            })
            .collect();
        let total_height: f32 = rows.iter().map(|row| row.height).sum();
        let mut scale = 0.86_f32.min((height - gap * (row_count - 1) as f32) / total_height);
        for row in &rows {
            scale = scale.min((width - gap * (row.windows.len() - 1) as f32) / row.width);
        }
        if scale > best_scale * 1.02 {
            best_rows = rows;
            best_scale = scale;
            best_gap = gap;
        }
    }

    let stack_height = best_rows.iter().map(|row| row.height * best_scale).sum::<f32>()
        + best_gap * (best_rows.len() - 1) as f32;
    let mut y = area.top + (height - stack_height) / 2.0;
    let mut targets = vec![RectF::default(); n];
    for row in best_rows {
        let row_width = row.width * best_scale + best_gap * (row.windows.len() - 1) as f32;
        let row_height = row.height * best_scale;
        let mut x = area.left + (width - row_width) / 2.0;
        let mut windows = row.windows.to_vec();
        windows.sort_by_key(|&i| i64::from(frames[i].left) + i64::from(frames[i].right));
        for i in windows {
            let window_width = frame_width(i) * best_scale;
            let window_height = frame_height(i) * best_scale;
            let top = y + (row_height - window_height) / 2.0;
            targets[i] = rf(x, top, x + window_width, top + window_height);
            x += window_width + best_gap;
        }
        y += row_height + best_gap;
    }
    targets
}
