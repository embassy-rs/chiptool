use log::*;
use serde::{Deserialize, Serialize};

use super::common::*;
use crate::ir::*;

#[derive(Debug, Serialize, Deserialize)]
pub struct DeleteInterrupts {
    pub devices: RegexSet,
    pub from: RegexSet,
}

impl DeleteInterrupts {
    pub fn run(&self, ir: &mut IR) -> anyhow::Result<()> {
        for id in match_all(ir.devices.keys().cloned(), &self.devices) {
            let d = get_mut!(ir, devices, &id)?;
            d.interrupts.retain(|i| {
                let delete = self.from.is_match(&i.name);
                if delete {
                    info!("deleting interrupt {}", &i.name);
                }
                !delete
            });
        }
        Ok(())
    }
}
