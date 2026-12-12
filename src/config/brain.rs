use laravel::config::Section;

/// Where the brain copy lives (never your only copy) and whether its private parts show.
#[derive(Debug, Clone, Section)]
pub struct Brain {
    #[env("BRAIN_PATH", required)]
    pub path: String,
    #[env("BRAIN_SHOW_PRIVATE", default = false)]
    pub show_private: bool,
}

impl Brain {
    pub fn open(&self) -> crate::brain::Brain {
        crate::brain::Brain::new(&self.path, self.show_private)
    }
}
