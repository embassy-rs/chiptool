use chiptool::{ir::IR, transform::delete_interrupts::DeleteInterrupts};

#[test]
fn deletes_only_matching_interrupts() {
    let mut ir: IR = serde_yaml::from_str(
        "
device/:
  nvic_priority_bits: 3
  peripherals: []
  interrupts:
    - { name: UART0_RX, value: 0 }
    - { name: WDT, value: 0 }
    - { name: WDT2, value: 1 }
",
    )
    .unwrap();
    let transform: DeleteInterrupts = serde_yaml::from_str("{ devices: .*, from: WDT }").unwrap();

    transform.run(&mut ir).unwrap();

    let names: Vec<_> = ir.devices[""].interrupts.iter().map(|i| &i.name).collect();
    assert_eq!(names, ["UART0_RX", "WDT2"]);
}
