use std::cell::RefCell;

use aero::Result;
use aero::command::hidden;
use slint::{ComponentHandle, Weak};

use crate::i18n::TEXTS;
use crate::report;
use crate::window::{AboutLabels, AboutWindow};

const AUTHOR_URL: &str = "https://github.com/ArchEmperor";

thread_local! {
    static OPENED: RefCell<Weak<AboutWindow>> = RefCell::default();
}

pub fn open() -> Result<()> {
    if let Some(ui) = OPENED.with_borrow(Weak::upgrade) {
        return Ok(ui.show()?);
    }
    let ui = AboutWindow::new()?;
    ui.set_labels(AboutLabels {
        title: TEXTS.about.get().into(),
        version: env!("CARGO_PKG_VERSION").into(),
        unofficial: TEXTS.unofficial.get().into(),
        author: TEXTS.author.get().into(),
        license: TEXTS.license.get().into(),
    });
    // Explorer opens the browser without our administrator rights.
    ui.on_open_author(|| {
        let explorer = hidden("explorer.exe").arg(AUTHOR_URL).spawn();
        report(explorer.map(drop).map_err(Into::into));
    });
    ui.show()?;
    OPENED.set(ui.as_weak());
    Ok(())
}
