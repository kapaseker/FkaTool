/// Screen message trait for unified handling of back messages
/// All child screen Message enums should implement this trait
pub trait ScreenMessage {
    /// Check if the message is a back message
    fn is_back(&self) -> bool;
}

