//! 共享组件通用词（工单 02 迁入，评审后收编 `resource::strings` 的跨页共享条目）：
//! 跨页面复用的按钮/操作/标签文字，经 `text()`/`translate()` 语言接口获取。

use super::TextEntry;

/// 共享通用词 ID。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommonText {
    /// 表格错误态的重试按钮。
    Retry,
    /// 工具弹窗「刷新」。
    Refresh,
    /// 工具弹窗「关闭」。
    Close,
    /// 跨页共享：保存按钮。
    Save,
    /// 跨页共享：取消按钮。
    Cancel,
    /// 跨页共享：编辑按钮。
    Edit,
    /// 跨页共享：删除按钮。
    Delete,
    /// 跨页共享：删除确认按钮。
    ConfirmDelete,
    /// 跨页共享：编辑模式开关标签。
    EditMode,
    /// 跨页共享：名称字段标签。
    FieldName,
    /// 跨页共享：目录字段标签。
    FieldDir,
    /// 跨页共享：条目计数（原 `strings::ITEM_COUNT` 位置 `{}` 已改具名 `{count}`）。
    ItemCount,
    /// 跨页共享：复制成功 toast。
    Copied,
    /// 跨页共享：签名 SHA1 行标签。
    Sha1Label,
    /// 跨页共享：签名 SHA256 行标签。
    Sha256Label,
}

impl CommonText {
    /// 全部变体，供一致性单测遍历。
    pub const ALL: &[CommonText] = &[
        CommonText::Retry,
        CommonText::Refresh,
        CommonText::Close,
        CommonText::Save,
        CommonText::Cancel,
        CommonText::Edit,
        CommonText::Delete,
        CommonText::ConfirmDelete,
        CommonText::EditMode,
        CommonText::FieldName,
        CommonText::FieldDir,
        CommonText::ItemCount,
        CommonText::Copied,
        CommonText::Sha1Label,
        CommonText::Sha256Label,
    ];
}

impl TextEntry for CommonText {
    fn zh(self) -> &'static str {
        match self {
            CommonText::Retry => "重试",
            CommonText::Refresh => "刷新",
            CommonText::Close => "关闭",
            CommonText::Save => "保存",
            CommonText::Cancel => "取消",
            CommonText::Edit => "编辑",
            CommonText::Delete => "删除",
            CommonText::ConfirmDelete => "确认",
            CommonText::EditMode => "编辑模式",
            CommonText::FieldName => "名称",
            CommonText::FieldDir => "目录",
            CommonText::ItemCount => "{count} 项",
            CommonText::Copied => "已复制",
            CommonText::Sha1Label => "SHA1",
            CommonText::Sha256Label => "SHA256",
        }
    }

    fn params(self) -> &'static [&'static str] {
        match self {
            CommonText::ItemCount => &["count"],
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CommonText;
    use crate::resource::text::{assert_falls_back_to_zh, assert_templates_match_params};

    /// 无参条目：模板不得含占位符。
    #[test]
    fn templates_match_declared_params() {
        assert_templates_match_params(CommonText::ALL);
    }

    /// 语言回退：未翻译语言取中文默认值。
    #[test]
    fn untranslated_falls_back_to_zh() {
        assert_falls_back_to_zh(CommonText::ALL);
    }
}
