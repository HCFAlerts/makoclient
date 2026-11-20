mod detect;
mod env;
mod feather;
mod hud;
mod keys;
mod lunar;
mod mods;
mod options;
mod reader;
mod report;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testutil;

pub use detect::detect;
pub use env::Env;
pub use report::{Client, ImportReport, Install, ModChange, Reason, Support, Unmapped};

use options::KeyMode;
use report::note;

pub fn import(install: &Install) -> ImportReport {
    let mut report = ImportReport::new(install);
    if install.support == Support::NotSupportedYet {
        report
            .unmapped
            .push(note(install.client.name(), Reason::NotSupportedYet));
        return report;
    }
    match install.client {
        Client::Lunar => lunar::import(install, &mut report),
        Client::Feather | Client::Dawn => feather::import(install, &mut report),
        Client::Vanilla => import_vanilla(install, &mut report),
        Client::Badlion => report
            .unmapped
            .push(note(install.client.name(), Reason::NotSupportedYet)),
    }
    report
}

fn import_vanilla(install: &Install, report: &mut ImportReport) {
    let mut scan = reader::Scan::default();
    let path = install.game_dir.join("options.txt");
    if let Some(text) = scan.text(&path, "options.txt") {
        let mapped = options::map_options(&options::parse_pairs(&text), KeyMode::NamesAndCodes);
        report.option_lines = mapped.lines;
        scan.unmapped.extend(mapped.unmapped);
    }
    report.unmapped.extend(scan.unmapped);
}
