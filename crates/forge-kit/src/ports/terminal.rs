use std::io;

use zeroize::Zeroizing;

pub trait Terminal {
    fn line(&mut self, prompt: &str) -> io::Result<String>;
    fn secret(&mut self, prompt: &str) -> io::Result<Zeroizing<String>>;
    fn is_interactive(&self) -> bool;
}
