//! Standard library: `nixe.crypto` -- Cryptographic primitives.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.crypto.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        "hash" => Some(not_yet("crypto.hash")),
        "encrypt" => Some(not_yet("crypto.encrypt")),
        "decrypt" => Some(not_yet("crypto.decrypt")),
        "sign" => Some(not_yet("crypto.sign")),
        "verify" => Some(not_yet("crypto.verify")),
        "generate_keypair" => Some(not_yet("crypto.generate_keypair")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.crypto` object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
