//! 共享组件通用词（工单 02 迁入）：跨页面复用的按钮/操作文字。
//!
//! `SAVE/CANCEL/EDIT/DELETE` 等仍留 `resource::strings`，由各页面工单收编；
//! 本文件只收当前已被共享组件/外壳使用的条目。

use super::{Lang, TextEntry};

/// 共享通用词 ID。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommonText {
    /// 表格错误态的重试按钮。
    Retry,
    /// 工具弹窗「刷新」。
    Refresh,
    /// 工具弹窗「关闭」。
    Close,
}

impl CommonText {
    /// 全部变体，供一致性单测遍历。
    pub const ALL: &[CommonText] = &[CommonText::Retry, CommonText::Refresh, CommonText::Close];
}

impl TextEntry for CommonText {
    fn zh(self) -> &'static str {
        match self {
            CommonText::Retry => "重试",
            CommonText::Refresh => "刷新",
            CommonText::Close => "关闭",
        }
    }

    fn translated(self, _lang: Lang) -> Option<&'static str> {
        // 当前仅中文；未来翻译接在这里，缺失自动回退 zh。
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::text::{placeholders, translate};

    /// 无参条目：模板不得含占位符。
    #[test]
    fn templates_match_declared_params() {
        for &id in CommonText::ALL {
            assert_eq!(
                placeholders(id.zh()),
                id.params().to_vec(),
                "{id:?} 模板与参数不匹配"
            );
        }
    }

    /// 语言回退：未翻译语言取中文默认值。
    #[test]
    fn untranslated_falls_back_to_zh() {
        for &id in CommonText::ALL {
            assert_eq!(translate(id, Lang::En), id.zh(), "{id:?} 回退失败");
        }
    }
}
