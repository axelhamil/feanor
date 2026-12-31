use zeroize::Zeroizing;

const LONGEST: usize = 255;

pub(crate) type Secret = Zeroizing<String>;

pub(crate) struct Field {
    text: Secret,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            text: Zeroizing::new(String::with_capacity(LONGEST)),
        }
    }
}

impl Field {
    pub(crate) fn holding(text: &str) -> Self {
        let mut field = Self::default();
        text.chars().for_each(|typed| field.push(typed));
        field
    }

    pub(crate) fn push(&mut self, typed: char) {
        if self.text.len() + typed.len_utf8() <= LONGEST && !typed.is_control() {
            self.text.push(typed);
        }
    }

    pub(crate) fn erase(&mut self) {
        self.text.pop();
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn secret(&self) -> Secret {
        self.text.clone()
    }

    pub(crate) fn masked(&self) -> String {
        "*".repeat(self.text.chars().count())
    }
}
