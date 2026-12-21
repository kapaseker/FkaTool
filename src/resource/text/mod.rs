//! 文字资源：类型化 ID + 按语言选择 + 中文默认回退 + 具名参数模板。
//!
//! 组织方式（后续工单照此迁移）：
//! - 每个页面/领域在 `resource/text/<domain>.rs` 定义自己的枚举（变体即类型化 ID），
//!   实现 [`TextEntry`]；跨页共享通用词收在 [`common::CommonText`]，
//!   `resource::strings` 只留不参与翻译的可执行文件标识。
//! - 获取入口：[`text`]（当前语言）、[`translate`]（指定语言，缺翻译回退中文）、
//!   [`format`]（具名参数模板，占位符 `{name}`）。
//! - 模板中除占位符外不要出现字面 `{` `}`；参数不匹配在测试（debug）下断言失败。
//! - OS 差异文字在 `zh()` 定义处用 `cfg!` 选择，调用方使用同一 ID。
//! - 新增语言：给 [`Lang`] 加变体，在领域枚举上实现 `translated`；未覆盖条目自动回退中文。

pub mod apk;
pub mod common;
pub mod device;
pub mod repo;
pub mod settings;
pub mod shell;
pub mod startup;

pub use apk::ApkText;
pub use common::CommonText;
pub use device::DeviceText;
pub use repo::RepoText;
pub use settings::SettingsText;
pub use shell::ShellText;
pub use startup::StartupText;

/// 语言变体。当前仅中文落地；`En` 为未来翻译预留，未翻译条目回退中文。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    /// 当前界面语言。固定中文；语言切换/系统语言检测将来接在这里。
    pub const fn current() -> Lang {
        Lang::Zh
    }
}

/// 文字资源条目：领域枚举实现本 trait，变体即类型化 ID（不存在的 ID 编译期报错）。
pub trait TextEntry: Copy {
    /// 中文（默认语言），每个条目必须定义。
    fn zh(self) -> &'static str;

    /// 指定语言的译文；返回 `None` 回退中文。
    fn translated(self, _lang: Lang) -> Option<&'static str> {
        None
    }

    /// 带参条目所需的具名参数（与模板 `{name}` 占位符一致）；无参条目为空。
    fn params(self) -> &'static [&'static str] {
        &[]
    }
}

/// 按当前语言获取文字。
pub fn text<E: TextEntry>(id: E) -> &'static str {
    translate(id, Lang::current())
}

/// 按指定语言获取文字；缺失翻译回退中文。
pub fn translate<E: TextEntry>(id: E, lang: Lang) -> &'static str {
    if lang == Lang::Zh {
        return id.zh();
    }
    id.translated(lang).unwrap_or_else(|| id.zh())
}

/// 格式化具名参数模板：把模板中的 `{name}` 替换为 `args` 里同名项的值。
///
/// 模板与参数不匹配在 debug 构建（`cargo test`）下断言失败；
/// 各领域的模板/声明一致性由领域单测遍历校验。
pub fn format<E: TextEntry>(id: E, args: &[(&str, &str)]) -> String {
    debug_assert!(
        id.params().iter().all(|p| args.iter().any(|(k, _)| k == p)),
        "text::format 缺少参数：需要 {:?}，实际 {args:?}",
        id.params()
    );
    debug_assert!(
        args.iter().all(|(k, _)| id.params().iter().any(|p| p == k)),
        "text::format 多余参数：只允许 {:?}，实际 {args:?}",
        id.params()
    );
    substitute(text(id), args)
}

/// 模板替换实现（与语言无关，供测试直接喂模板）。
pub fn substitute(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        let name = &rest[open + 1..open + close];
        out.push_str(&rest[..open]);
        match args.iter().find(|(k, _)| *k == name) {
            Some((_, value)) => out.push_str(value),
            None => {
                out.push('{');
                out.push_str(name);
                out.push('}');
            }
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

/// 解析模板中的 `{name}` 占位符列表（按首次出现顺序，去重）。
pub fn placeholders(template: &str) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        let name = &rest[open + 1..open + close];
        if !name.is_empty() && !name.contains('{') && !names.contains(&name) {
            names.push(name);
        }
        rest = &rest[open + close + 1..];
    }
    names
}

/// 领域遍历单测共享助手：模板 `{name}` 占位符必须与声明的参数完全一致。
#[cfg(test)]
pub(crate) fn assert_templates_match_params<E: TextEntry + std::fmt::Debug>(all: &[E]) {
    for &id in all {
        assert_eq!(
            placeholders(id.zh()),
            id.params().to_vec(),
            "{id:?} 模板与参数不匹配"
        );
    }
}

/// 领域遍历单测共享助手：未翻译语言取中文默认值。
#[cfg(test)]
pub(crate) fn assert_falls_back_to_zh<E: TextEntry + std::fmt::Debug>(all: &[E]) {
    for &id in all {
        if let Some(en) = id.translated(Lang::En) {
            assert_eq!(
                placeholders(en),
                id.params().to_vec(),
                "{id:?} 英文参数不匹配"
            );
        } else {
            assert_eq!(translate(id, Lang::En), id.zh(), "{id:?} 回退失败");
        }
    }
}

/// 上一帧渲染出的全部文本（按钮标签经 `test_text` 记录），用于文字资源贯通断言。
#[cfg(test)]
pub(crate) fn rendered_texts(window: &gpui_kit::gpui::Window) -> Vec<String> {
    gpui_kit::base::test_support::texts(window)
        .into_iter()
        .map(|entry| entry.text().to_string())
        .collect()
}

#[cfg(test)]
pub(crate) fn has(texts: &[String], want: &str) -> bool {
    texts.iter().any(|t| t == want)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Demo {
        Plain,
        Greeting,
    }
    impl TextEntry for Demo {
        fn zh(self) -> &'static str {
            match self {
                Demo::Plain => "你好",
                Demo::Greeting => "你好，{name}，共 {count} 项",
            }
        }
        fn params(self) -> &'static [&'static str] {
            match self {
                Demo::Plain => &[],
                Demo::Greeting => &["name", "count"],
            }
        }
    }

    #[test]
    fn named_arguments_are_substituted() {
        let s = substitute(
            "你好，{name}，共 {count} 项",
            &[("count", "3"), ("name", "scrcpy")],
        );
        assert_eq!(s, "你好，scrcpy，共 3 项");
    }

    #[test]
    fn unknown_placeholder_is_kept() {
        assert_eq!(
            substitute("值：{missing}", &[("other", "x")]),
            "值：{missing}"
        );
    }

    #[test]
    fn placeholders_parse_in_order_and_dedupe() {
        assert_eq!(placeholders("{a} 与 {b} 与 {a}"), vec!["a", "b"]);
        assert_eq!(placeholders("无参数"), Vec::<&str>::new());
    }

    #[test]
    fn template_and_declared_params_agree() {
        for id in [Demo::Plain, Demo::Greeting] {
            assert_eq!(
                placeholders(id.zh()),
                id.params().to_vec(),
                "{id:?} 模板与参数不匹配"
            );
        }
    }

    #[test]
    fn missing_translation_falls_back_to_zh() {
        assert_eq!(translate(Demo::Plain, Lang::En), "你好");
        assert_eq!(text(Demo::Plain), "你好");
    }
}
