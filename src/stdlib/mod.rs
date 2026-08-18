//! Standard library dispatch infrastructure.
//!
//! Central router that delegates stdlib function calls to per-module
//! dispatch functions. Each module exports `dispatch()` and `dispatch_method()`.

use crate::interp::Value;

/// Result type for all stdlib dispatch functions.
pub type StdlibResult = Result<Value, String>;

pub mod browser;
pub mod compress;
pub mod copy;
pub mod copy_engine;
pub mod crypto;
#[cfg(feature = "stealth-http")]
pub mod stealth_http;
pub mod deals;
pub mod docs;
pub mod edgar;
pub mod env;
pub mod filter;
pub mod filings;
pub mod forensics;
pub mod fs;
pub mod gama_api;
pub mod html;
pub mod http;
pub mod io_backend;
pub mod json;
pub mod log;
pub mod market;
pub mod math;
pub mod mesh;
pub mod net;
pub mod osint;
pub mod platform;
pub mod process;
pub mod rand;
pub mod regex;
pub mod sync;
pub mod time;
pub mod transfer;
pub mod transfer_net;
pub mod url;
pub mod beehiiv;
pub mod medium;
pub mod substack;
pub mod cxense;
pub mod wordpress;
pub mod ghost;
pub mod oauth;
pub mod jwt;
pub mod sso;
pub mod escalation;
pub mod azure_app_proxy;
pub mod azure_sql;
pub mod azure_phish;

/// Dispatch a stdlib function call by module and function name.
///
/// Returns `Some(Ok(value))` on success, `Some(Err(msg))` if the function
/// is known but failed, or `None` if the module/function is not recognized
/// (allowing the caller to fall through to other dispatch mechanisms).
pub fn dispatch(module: &str, function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match module {
        "browser" => browser::dispatch(function, args),
        "compress" => compress::dispatch(function, args),
        "copy" => copy::dispatch(function, args),
        "crypto" => crypto::dispatch(function, args),
        "deals" => deals::dispatch(function, args),
        "docs" => docs::dispatch(function, args),
        "edgar" => edgar::dispatch(function, args),
        "env" => env::dispatch(function, args),
        "filter" => filter::dispatch(function, args),
        "filings" => filings::dispatch(function, args),
        "forensics" => forensics::dispatch(function, args),
        "fs" => fs::dispatch(function, args),
        "gama_api" => gama_api::dispatch(function, args),
        "html" => html::dispatch(function, args),
        "http" => http::dispatch(function, args),
        "json" => json::dispatch(function, args),
        "log" => log::dispatch(function, args),
        "market" => market::dispatch(function, args),
        "math" => math::dispatch(function, args),
        "mesh" => mesh::dispatch(function, args),
        "MeshNode" => mesh::dispatch(function, args),
        "net" => net::dispatch(function, args),
        "osint" => osint::dispatch(function, args),
        // Capitalized OSINT type namespaces route through osint dispatch with full name
        "Target" | "TechStack" | "DomainIntel" | "ASNIntel" | "EmailIntel" | "IntelGraph"
        | "IntelReport" | "Scanner" | "ScanScope" | "IOCEnrichment" | "WebArchive" | "ScanDB" => {
            osint::dispatch(&format!("{module}.{function}"), args)
        }
        // Phase 38: Digital Forensics & STIX type namespaces
        "EvidenceChain" | "MemoryDump" | "DiskImage" | "FileCarver" | "NetworkCapture"
        | "VolatileData" | "StixBundle" | "AttackTechnique" => {
            forensics::dispatch(&format!("{module}.{function}"), args)
        }
        "process" => process::dispatch(function, args),
        "rand" => rand::dispatch(function, args),
        "regex" => regex::dispatch(function, args),
        "time" => time::dispatch(function, args),
        "transfer" => transfer::dispatch(function, args),
        "transfer_net" => transfer_net::dispatch(function, args),
        // Phase 59: QuicTransfer QUIC file transfer
        "QuicTransfer" => transfer_net::dispatch(function, args),
        // Phase 60: Code phrase, relay, resume
        "TransferCode" | "Relay" => transfer_net::dispatch(function, args),
        // Phase 61: Multi-file, folder, compression, parallel, bandwidth, watch
        "MultiTransfer" | "TransferCompress" | "ParallelConfig" | "BandwidthConfig"
        | "WatchSession" => transfer_net::dispatch(function, args),
        // Phase 55: TallowTransfer type namespaces route through transfer dispatch
        "Transfer" | "FileCopy" | "FileVault" | "DeltaSync" | "Compress" => {
            transfer::dispatch(&format!("{module}.{function}"), args)
        }
        // Phase 56: TallowTransfer Network type namespaces
        "TransferSession" | "TransferStream" | "ErasureCode" | "NetworkPath" => {
            transfer::dispatch(&format!("{module}.{function}"), args)
        }
        // Phase 57: Peer/Swarm/DHT/Manifest type namespaces
        "Peer" | "Swarm" | "Dht" | "Manifest" => {
            transfer::dispatch(&format!("{module}.{function}"), args)
        }
        "url" => url::dispatch(function, args),
        "sync" => sync::dispatch(function, args),
        "beehiiv" => beehiiv::dispatch(function, args),
        "medium" => medium::dispatch(function, args),
        "cxense" => cxense::dispatch(function, args),
        "substack" => substack::dispatch(function, args),
        "wordpress" => wordpress::dispatch(function, args),
        "ghost" => ghost::dispatch(function, args),
        "oauth" => oauth::dispatch(function, args),
        "jwt" => jwt::dispatch(function, args),
        "sso" => sso::dispatch(function, args),
        "escalation" => escalation::dispatch(function, args),
        "azure_app_proxy" => azure_app_proxy::dispatch(function, args),
        "azure_sql" => azure_sql::dispatch(function, args),
        "azure_phish" => azure_phish::dispatch(function, args),
        _ => None,
    }
}

/// Dispatch a method call on a stdlib object type.
///
/// Matches on the struct name of `Value::Struct` variants to route
/// method calls to the appropriate module. Returns `None` if the
/// object type is not a stdlib type.
///
/// Phase 11: All arms are placeholders returning None.
/// Phase 12-13 will add: FileInfo, JsonValue, Timestamp, Duration,
/// UrlParts, Regex, HttpClient, Process.
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, .. } = object {
        match name.as_str() {
            "FileInfo" => fs::dispatch_method(object, method, args),
            "FilterFileInfo" | "FilterProfile" | "FilterResult" | "FilterPredicate" => {
                filter::dispatch_method(object, method, args)
            },
            "FsWatcher" => fs::dispatch_method(object, method, args),
            "HtmlDocument" => html::dispatch_method(object, method, args),
            "HtmlElement" => html::dispatch_method(object, method, args),
            // json, time, and url types are handled inline in interp.rs;
            // their dispatch_method implementations return None unconditionally.
            "Regex" => regex::dispatch_method(object, method, args),
            "HttpListener" | "Response" => http::dispatch_method(object, method, args),
            "ChildProcess" => process::dispatch_method(object, method, args),
            "IntelGraph" | "IntelEntity" | "IntelEdge" | "IntelReport" | "Finding" | "Target"
            | "SubdomainResult" | "TechStack" | "Technology" | "Provenance" | "DomainIntel"
            | "ASNIntel" | "EmailIntel" | "DocumentMeta" | "SpfResult" | "DmarcResult"
            | "BreachResult" | "ScanScope" | "ScanResult" | "IOCEnrichment"
            | "EnrichmentResult" | "WebArchive" | "Snapshot" | "ScanDB" | "ScanRecord" => {
                osint::dispatch_method(object, method, args)
            }
            // Phase 38: Digital Forensics struct types
            "EvidenceChain" | "EvidenceEntry" | "MemoryDump" | "DiskImage" | "CarvedFile"
            | "NetworkCapture" | "VolatileData" | "StixBundle" | "StixObject"
            | "AttackTechnique" | "Connection" | "ProcessInfo" => {
                forensics::dispatch_method(object, method, args)
            }
            // Phase 02: Copy + Verification engine struct types
            "CopyStats" | "MerkleTree" => copy::dispatch_method(object, method, args),
            // Phase 55: TallowTransfer struct types
            "ChunkInfo"
            | "FileEntry"
            | "DeltaResult"
            | "EncryptResult"
            | "DecryptResult"
            | "CompressibilityResult"
            | "ManifestInfo" => transfer::dispatch_method(object, method, args),
            // Phase 56: TallowTransfer Network struct types
            "TransferSession" | "TransferStream" | "TransferProgress" | "ErasureEncoded"
            | "ErasureDecoded" | "ErasureStatus" | "NetworkPath" | "PathEstimate" => {
                transfer::dispatch_method(object, method, args)
            }
            // Phase 57: Peer/Swarm/DHT struct types
            "Peer" | "AnnounceResult" | "Swarm" | "SwarmStatus" | "Schedule" | "Assignment"
            | "DhtNode" | "DhtAnnounce" | "DhtLookup" => {
                transfer::dispatch_method(object, method, args)
            }
            // Phase 59: QuicTransfer struct types
            "QuicServer" | "QuicConnection" | "QuicStatus" | "TransferResult" | "ReceiveResult"
            | "SendResult" => transfer_net::dispatch_method(object, method, args),
            // Phase 60: Code phrase, relay, resume struct types
            "TransferCode" | "CodeSession" | "RelayServer" | "RelaySendResult"
            | "RelayReceiveResult" => transfer_net::dispatch_method(object, method, args),
            // Phase 61: Multi-file, folder, compression, parallel, bandwidth, watch struct types
            "MultiTransferResult"
            | "DirTransferResult"
            | "CompressedTransfer"
            | "ParallelConfig"
            | "BandwidthConfig"
            | "WatchSession"
            | "WatchChanges"
            | "WatchEntry" => transfer_net::dispatch_method(object, method, args),
            // Document generator struct types
            "ExcelWorkbook" | "ExcelSheet" | "WordDocument" | "DocElement" => {
                docs::dispatch_method(object, method, args)
            }
            "BrowserSurfaceManifest" | "BrowserSurfaceEntry" | "BrowserPipeTransportStatus"
            | "BrowserFallbackBoundary" | "BrowserFallbackServiceStatus" => {
                browser::dispatch_method(object, method, args)
            }
            "MeshNode" | "PeerInfo" => mesh::dispatch_method(object, method, args),
            "GrpcServer" => net::dispatch_method(object, method, args),
            "GrpcClient" => net::dispatch_method(object, method, args),
            "QuicStream" => net::dispatch_method(object, method, args),
            "WebSocket" => net::dispatch_method(object, method, args),
            "PacketCapture" => net::dispatch_method(object, method, args),
            "TorPool" => net::dispatch_method(object, method, args),
            "ProxyChain" => net::dispatch_method(object, method, args),
            "Tunnel" => net::dispatch_method(object, method, args),
            "OnionAddr" => net::dispatch_method(object, method, args),
            "TrafficShape" => net::dispatch_method(object, method, args),
            "Transport" => net::dispatch_method(object, method, args),
            "TcpServer" => net::dispatch_method(object, method, args),
            "UdpServer" => net::dispatch_method(object, method, args),
            "TcpConnection" => net::dispatch_method(object, method, args),
            // Sync concurrency primitives
            "SyncMutex" | "SyncRwLock" | "SyncBarrier" | "SyncOnce" => {
                sync::dispatch_method(object, method, args)
            }
            // Phase 7 — Sync engine file sync structs
            "SyncPair" | "SyncStatus" | "SyncFileEntry" | "MeshConfig"
            | "Resolution" | "SyncHistoryEntry" => {
                sync::dispatch_method(object, method, args)
            }
            _ => None,
        }
    } else {
        let _ = method;
        let _ = args;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_module_dispatch_returns_some() {
        // fs.read_file is now implemented — returns an error for missing file (not "not yet")
        let result = dispatch(
            "fs",
            "read_file",
            vec![Value::String("__nonexistent__.txt".into())],
        );
        assert!(result.is_some(), "fs.read_file should be routable");
        let err = result.unwrap();
        assert!(err.is_err(), "reading nonexistent file should return Err");
        assert!(
            err.unwrap_err().contains("fs.read_file"),
            "error should mention fs.read_file"
        );
    }

    #[test]
    fn unknown_module_dispatch_returns_none() {
        let result = dispatch("unknown_module", "anything", vec![]);
        assert!(result.is_none(), "unknown module should return None");
    }

    #[test]
    fn unknown_function_in_known_module_returns_none() {
        let result = dispatch("fs", "nonexistent_function", vec![]);
        assert!(result.is_none(), "unknown function should return None");
    }

    #[test]
    fn stub_functions_return_not_yet_implemented() {
        // Functions that have NO inline interp.rs implementation — these return
        // Some(Err("not yet implemented")) to give users a descriptive error.
        // net.connect and http.server are now fully implemented — they are
        // routable (return Some) and no longer carry a "not yet implemented"
        // error message.
        //
        // net.connect with no args → Some(Err("missing argument"))
        let result = dispatch("net", "connect", vec![]);
        assert!(result.is_some(), "net.connect should be routable");
        assert!(
            result.unwrap().is_err(),
            "net.connect with no args should return Err"
        );

        // http.server is now routed to http_listen — verify it is routable.
        // Actual binding may fail in CI (port in use), but it should not return None.
        let result = dispatch("http", "server", vec![Value::Int(0)]); // port 0 = OS picks free port
        assert!(result.is_some(), "http.server should be routable");
    }

    #[test]
    fn inline_implemented_functions_fall_through() {
        // Functions already implemented inline in interp.rs — these return
        // None so the call falls through to the existing match block.
        let inline = [
            ("fs", "exists"),
            ("math", "sqrt"),
            // time.now now intercepted by stdlib (Phase 12-03, returns millis)
            ("env", "get"),
            ("log", "info"),
            ("json", "parse"),
            ("url", "parse"),
        ];

        for (module, function) in &inline {
            let result = dispatch(module, function, vec![]);
            assert!(
                result.is_none(),
                "{module}.{function} has inline impl — should return None for fallthrough"
            );
        }
    }

    #[test]
    fn dispatch_method_returns_none_for_non_stdlib_types() {
        let result = dispatch_method(&Value::String("test".into()), "method", vec![]);
        assert!(
            result.is_none(),
            "dispatch_method should return None for String values"
        );
    }

    #[test]
    fn dispatch_method_returns_none_for_unknown_struct() {
        let result = dispatch_method(
            &Value::Struct {
                name: "UnknownStruct".to_string(),
                fields: vec![],
            },
            "method",
            vec![],
        );
        assert!(
            result.is_none(),
            "dispatch_method should return None for unknown struct types"
        );
    }
}
