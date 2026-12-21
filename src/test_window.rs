//! gpui-kit 0.13 起 `open_window` 改为异步（返回 `Task`），测试夹具需要同步拿到
//! 窗口句柄。按上游 gpui-kit `tests/common/mod.rs` 的做法，用 `TestAppContext`
//! 的同步窗口并手动挂载 `base::Root`。
#![allow(dead_code)]

use gpui_kit::TestAppContext;
use gpui_kit::base::Root;
use gpui_kit::gpui::{AnyWindowHandle, App, Context, Entity, Pixels, Render, Size, Window};

/// 同步打开带 Root 的测试窗口。`window_size` 为 `None` 时使用测试显示器的
/// 最大化尺寸（等价于旧代码的默认 `WindowOptions`）。
pub fn open_test_window<V: Render + 'static>(
    cx: &mut TestAppContext,
    window_size: Option<Size<Pixels>>,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> (AnyWindowHandle, Entity<V>) {
    let mut content = None;
    let builder = |window: &mut Window, cx: &mut Context<Root>| {
        let view = build(window, cx);
        content = Some(view.clone());
        Root::new(view, window, cx)
    };
    let handle = match window_size {
        Some(s) => cx.open_window(s, builder),
        None => cx.add_window(builder),
    };
    (
        handle.into(),
        content.expect("open_test_window ran its builder"),
    )
}
