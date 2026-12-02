//! Turns an image's imports into bind records.
//!
//! This is the offline half of binding: a [`Resolver`] supplies the address and
//! provenance for each `dll!symbol`, and the planner records module, symbol,
//! resolved name, address, provenance and signature claim. The Windows IAT write
//! and the map/load step consume the same records.

use riptide_pe::{ImageInfo, ImportSymbol};

use crate::bind::{BindRecord, Provenance, SignatureClaim, Symbol};

/// What a resolver decided for one import.
#[derive(Clone, Debug)]
pub enum Resolution {
    Ours {
        name: String,
        address: usize,
        claim: &'static SignatureClaim,
    },
    Host {
        name: Option<String>,
        address: usize,
    },
    Title {
        name: Option<String>,
        address: usize,
    },
    Stub {
        reason: &'static str,
    },
}

/// Supplies one resolution per import.
pub trait Resolver {
    fn resolve(&self, module: &str, symbol: &ImportSymbol) -> Resolution;
}

/// The binding plan in image order.
#[derive(Clone, Debug, Default)]
pub struct BindReport {
    pub records: Vec<BindRecord>,
}

impl BindReport {
    /// The first deliberate stub or missing import, in image order. This is the
    /// line the boot report opens with when binding is what failed.
    pub fn first_failure(&self) -> Option<&BindRecord> {
        self.records
            .iter()
            .find(|record| record.provenance == Provenance::Stub)
    }

    pub fn count(&self, provenance: Provenance) -> usize {
        self.records
            .iter()
            .filter(|record| record.provenance == provenance)
            .count()
    }

    pub fn total(&self) -> usize {
        self.records.len()
    }
}

/// Plans every import in an image, in image order.
pub fn plan_image(image: &ImageInfo, resolver: &dyn Resolver) -> BindReport {
    let mut imports = Vec::new();
    for module in image.imports.iter().chain(&image.delay_imports) {
        for entry in &module.entries {
            imports.push((module.dll.as_str(), &entry.symbol));
        }
    }
    plan_imports(imports, resolver)
}

/// Plans an explicit list of imports. Used by tests and by callers that already
/// have a module/symbol list.
pub fn plan_imports<'a>(
    imports: impl IntoIterator<Item = (&'a str, &'a ImportSymbol)>,
    resolver: &dyn Resolver,
) -> BindReport {
    let mut records = Vec::new();
    for (module, pe_symbol) in imports {
        let symbol = symbol_from_pe(pe_symbol);
        let resolution = resolver.resolve(module, pe_symbol);
        let mut record = match resolution {
            Resolution::Ours {
                name,
                address,
                claim,
            } => {
                if !claim.function.eq_ignore_ascii_case(&name) {
                    BindRecord::stub(
                        module,
                        symbol,
                        "HLE claim name does not match the resolved export name",
                    )
                } else {
                    let mut record = BindRecord::ours(module, symbol, address, claim);
                    record.resolved_name = Some(name);
                    record
                }
            }
            Resolution::Host { name, address } => {
                let mut record = BindRecord::host(module, symbol, address);
                record.resolved_name = name;
                record
            }
            Resolution::Title { name, address } => {
                let mut record = BindRecord::title(module, symbol, address);
                record.resolved_name = name;
                record
            }
            Resolution::Stub { reason } => BindRecord::stub(module, symbol, reason),
        };
        // A stub must not keep an address; it is a deliberate failure.
        if record.provenance == Provenance::Stub {
            record.address = 0;
        }
        records.push(record);
    }
    BindReport { records }
}

fn symbol_from_pe(symbol: &ImportSymbol) -> Symbol {
    match symbol {
        ImportSymbol::Name { name, .. } => Symbol::Name(name.clone()),
        ImportSymbol::Ordinal(ordinal) => Symbol::Ordinal(*ordinal),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bind::claim;

    struct Fake;

    impl Resolver for Fake {
        fn resolve(&self, module: &str, symbol: &ImportSymbol) -> Resolution {
            match (module, symbol) {
                ("WS2_32.dll", ImportSymbol::Ordinal(4)) => Resolution::Ours {
                    name: "connect".into(),
                    address: 0x1000,
                    claim: claim("connect").expect("connect claim"),
                },
                ("WS2_32.dll", ImportSymbol::Ordinal(1)) => Resolution::Stub {
                    reason: "accept: loud failure WSAENETUNREACH; no host passthrough",
                },
                ("KERNEL32.dll", ImportSymbol::Name { name, .. }) if name == "GetTickCount" => {
                    Resolution::Host {
                        name: Some("GetTickCount".into()),
                        address: 0x2000,
                    }
                }
                ("Bink2Scarlett.dll", ImportSymbol::Name { name, .. }) => Resolution::Title {
                    name: Some(name.clone()),
                    address: 0x3000,
                },
                _ => Resolution::Stub {
                    reason: "unresolved in the fake resolver",
                },
            }
        }
    }

    #[test]
    fn plans_in_image_order_with_first_failure() {
        let connect = ImportSymbol::Ordinal(4);
        let accept = ImportSymbol::Ordinal(1);
        let tick = ImportSymbol::Name {
            hint: 0,
            name: "GetTickCount".into(),
        };
        let bink = ImportSymbol::Name {
            hint: 0,
            name: "BinkOpen".into(),
        };
        let imports = [
            ("WS2_32.dll", &connect),
            ("WS2_32.dll", &accept),
            ("KERNEL32.dll", &tick),
            ("Bink2Scarlett.dll", &bink),
        ];
        let report = plan_imports(imports, &Fake);

        assert_eq!(report.total(), 4);
        assert_eq!(report.count(Provenance::Ours), 1);
        assert_eq!(report.count(Provenance::Stub), 1);
        assert_eq!(report.count(Provenance::Host), 1);
        assert_eq!(report.count(Provenance::Title), 1);

        let failure = report.first_failure().expect("accept is the first failure");
        assert_eq!(failure.module, "WS2_32.dll");
        assert_eq!(failure.symbol, Symbol::Ordinal(1));
        assert_eq!(failure.address, 0);
        assert!(failure.note.contains("accept"));

        let ours = report
            .records
            .iter()
            .find(|record| record.provenance == Provenance::Ours)
            .expect("connect is ours");
        assert_eq!(ours.resolved_name.as_deref(), Some("connect"));
        assert!(ours.signature.is_some());
    }

    #[test]
    fn a_claim_whose_name_does_not_match_is_a_stub() {
        struct Mismatch;
        impl Resolver for Mismatch {
            fn resolve(&self, _: &str, _: &ImportSymbol) -> Resolution {
                Resolution::Ours {
                    name: "accept".into(),
                    address: 0x1000,
                    claim: claim("connect").expect("connect claim"),
                }
            }
        }
        let symbol = ImportSymbol::Name {
            hint: 0,
            name: "accept".into(),
        };
        let report = plan_imports([("WS2_32.dll", &symbol)], &Mismatch);
        assert_eq!(report.count(Provenance::Stub), 1);
        assert_eq!(report.first_failure().unwrap().address, 0);
    }
}
