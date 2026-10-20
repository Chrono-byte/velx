#[derive(Clone)]
pub struct Wake(async_channel::Sender<()>);
impl Default for Wake {
    fn default() -> Self {
        Self::channel().0
    }
}
impl Wake {
    pub fn channel() -> (Self, async_channel::Receiver<()>) {
        let (tx, rx) = async_channel::bounded(1);
        (Self(tx), rx)
    }
    pub fn request_repaint(&self) {
        let _ = self.0.try_send(());
    }
}
