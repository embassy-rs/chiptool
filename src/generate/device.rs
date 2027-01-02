use std::fmt::Write as _;

use anyhow::Result;
use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;

use crate::ir::*;
use crate::util;

use super::{sorted, with_defmt_cfg_attr};

pub fn render_device_x(_ir: &IR, d: &Device) -> Result<String> {
    let mut device_x = String::new();
    for i in sorted(&d.interrupts, |i| i.value) {
        writeln!(&mut device_x, "PROVIDE({} = DefaultHandler);", i.name)?;
    }
    Ok(device_x)
}

pub fn render(opts: &super::Options, ir: &IR, d: &Device, path: &str) -> Result<TokenStream> {
    let mut out = TokenStream::new();
    let span = Span::call_site();

    let mut interrupts = TokenStream::new();
    let mut from_arms = TokenStream::new();
    let mut peripherals = TokenStream::new();
    let mut vectors = TokenStream::new();
    let mut names = vec![];

    let mut pos = 0;
    for i in sorted(&d.interrupts, |i| i.value) {
        while pos < i.value {
            vectors.extend(quote!(Vector { _reserved: 0 },));
            pos += 1;
        }
        pos += 1;

        let name_uc = Ident::new(&i.name, span);
        let description = format!(
            "{} - {}",
            i.value,
            i.description
                .as_ref()
                .map(|s| util::respace(s))
                .as_ref()
                .map(|s| util::escape_brackets(s))
                .unwrap_or_else(|| i.name.clone())
        );

        let value = util::unsuffixed(i.value as u64);

        from_arms.extend(quote! {
            #value => Ok(Interrupt::#name_uc),
        });

        interrupts.extend(quote! {
            #[doc = #description]
            #name_uc = #value,
        });
        vectors.extend(quote!(Vector { _handler: #name_uc },));
        names.push(name_uc);
    }

    for p in sorted(&d.peripherals, |p| p.base_address) {
        let name = Ident::new(&p.name, span);
        let address = util::hex_usize(p.base_address);
        let doc = util::doc(&p.description);

        if let Some(block_name) = &p.block {
            let _b = ir.blocks.get(block_name);
            let path = util::relative_path(block_name, path);

            peripherals.extend(quote! {
                #doc
                pub const #name: #path = unsafe { #path::from_ptr(#address as _) };
            });
        } else {
            peripherals.extend(quote! {
                #doc
                pub const #name: *mut () = #address as _;
            });
        }
    }
    let num_of_interrupts = pos as u64;
    let num_of_interrupts_unsuffixed = util::unsuffixed(num_of_interrupts as u64);

    let derive_defmt = with_defmt_cfg_attr(&opts.defmt, quote! { derive(defmt::Format) });

    let max_interrupt_number = num_of_interrupts.saturating_sub(1);
    out.extend(quote!(
        #[derive(Copy, Clone, PartialEq, Eq)]
        #[cfg_attr(feature = "debug", derive(Debug))]
        #derive_defmt
        pub enum Interrupt {
            #interrupts
        }

        unsafe impl cortex_m::interrupt::InterruptNumber for Interrupt {
            #[inline(always)]
            fn number(self) -> u16 {
                self as u16
            }
        }

        unsafe impl cortex_m_types::InterruptNumber for Interrupt {
            const MAX_INTERRUPT_NUMBER: usize = #max_interrupt_number;

            #[inline(always)]
            fn number(self) -> usize {
                self as usize
            }

            /// Tries to convert a number to a valid interrupt.
            #[inline]
            fn from_number(value: usize) -> cortex_m_types::result::Result<Self> {
                if value > Self::MAX_INTERRUPT_NUMBER {
                    return Err(cortex_m_types::result::Error::IndexOutOfBounds {
                        index: value,
                        min: 0,
                        max: Self::MAX_INTERRUPT_NUMBER,
                    });
                }
                match value {
                    #from_arms
                    _ => Err(cortex_m_types::result::Error::InvalidVariant(value)),
                }
            }
        }

        #[cfg(feature = "rt")]
        mod _vectors {
            unsafe extern "C" {
                #(fn #names();)*
            }

            pub union Vector {
                _handler: unsafe extern "C" fn(),
                _reserved: u32,
            }

            #[unsafe(link_section = ".vector_table.interrupts")]
            #[unsafe(no_mangle)]
            pub static __INTERRUPTS: [Vector; #num_of_interrupts_unsuffixed] = [
                #vectors
            ];
        }

        #peripherals
    ));

    if let Some(nvic_priority_bits) = d.nvic_priority_bits {
        let bits = util::unsuffixed(u64::from(nvic_priority_bits));
        out.extend(quote! {
            /// Number available in the NVIC for configuring priority
            #[cfg(feature = "rt")]
            pub const NVIC_PRIO_BITS: u8 = #bits;
        });
    }

    out.extend(quote! {
        #[cfg(feature = "rt")]
        pub use cortex_m_rt::interrupt;
        #[cfg(feature = "rt")]
        pub use Interrupt as interrupt;
    });

    Ok(out)
}
