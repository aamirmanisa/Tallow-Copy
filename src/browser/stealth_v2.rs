//! Stealth V2 — comprehensive anti-detection evasion scripts.
//!
//! Addresses 20 detection vectors used by Google, Cloudflare, PerimeterX,
//! DataDome, and Akamai bot detection systems. Injected via
//! `Page.addScriptToEvaluateOnNewDocument` before any navigation.
//!
//! These scripts supplement the V1 evasions in `stealth.rs` — they are
//! injected AFTER V1 scripts to patch remaining gaps.

use super::stealth::StealthProfile;

// ─────────────────────────────────────────────────────────────────────────────
// 1. navigator.connection (Network Information API)
// Detection: headless Chrome returns undefined; real Chrome always has it.
// ─────────────────────────────────────────────────────────────────────────────

pub const CONNECTION_EVASION: &str = r#"
(() => {
    if (!navigator.connection) {
        const conn = {
            downlink: 10,
            effectiveType: '4g',
            onchange: null,
            rtt: 50,
            saveData: false,
            addEventListener: function() {},
            removeEventListener: function() {},
            dispatchEvent: function() { return true; }
        };
        Object.defineProperty(navigator, 'connection', {
            get: () => conn,
            configurable: true
        });
        Object.defineProperty(navigator, 'networkInformation', {
            get: () => conn,
            configurable: true
        });
    }
})();
"#;

// ─────────────────────────────────────────────────────────────────────────────
// 2. window.outerWidth / outerHeight (headless reports 0)
// Detection: if (outerWidth === 0 || outerHeight === 0) → bot
// ─────────────────────────────────────────────────────────────────────────────

pub fn screen_dimensions_script(profile: &StealthProfile) -> String {
    let (vw, vh) = profile.viewport;
    // outerWidth/Height should be slightly larger than viewport (chrome frame)
    let ow = vw + 16;  // window border
    let oh = vh + 88;  // chrome + toolbar
    let avail_h = vh + 48; // taskbar offset
    format!(
        r#"
(() => {{
    Object.defineProperty(window, 'outerWidth', {{ get: () => {ow}, configurable: true }});
    Object.defineProperty(window, 'outerHeight', {{ get: () => {oh}, configurable: true }});
    Object.defineProperty(window, 'innerWidth', {{ get: () => {vw}, configurable: true }});
    Object.defineProperty(window, 'innerHeight', {{ get: () => {vh}, configurable: true }});
    Object.defineProperty(screen, 'width', {{ get: () => {vw}, configurable: true }});
    Object.defineProperty(screen, 'height', {{ get: () => {vh}, configurable: true }});
    Object.defineProperty(screen, 'availWidth', {{ get: () => {vw}, configurable: true }});
    Object.defineProperty(screen, 'availHeight', {{ get: () => {avail_h}, configurable: true }});
    Object.defineProperty(screen, 'pixelDepth', {{ get: () => 24, configurable: true }});
    Object.defineProperty(screen, 'colorDepth', {{ get: () => 24, configurable: true }});
    Object.defineProperty(screen, 'orientation', {{
        get: () => ({{ angle: 0, type: 'landscape-primary', onchange: null }}),
        configurable: true
    }});
}})();
"#
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// 3. performance.memory (missing in headless)
// Detection: if (!performance.memory) → bot
// ─────────────────────────────────────────────────────────────────────────────

pub const PERFORMANCE_MEMORY_EVASION: &str = r#"
(() => {
    if (!performance.memory) {
        const mem = {
            jsHeapSizeLimit: 2197815296,
            totalJSHeapSize: 35731968 + Math.floor(Math.random() * 10000000),
            usedJSHeapSize: 22123456 + Math.floor(Math.random() * 5000000)
        };
        Object.defineProperty(performance, 'memory', {
            get: () => mem,
            configurable: true,
            enumerable: true
        });
    }
})();
"#;

// ─────────────────────────────────────────────────────────────────────────────
// 4. performance.now() timing noise
// Detection: perfectly linear time increments = headless
// ─────────────────────────────────────────────────────────────────────────────

pub const PERFORMANCE_TIMING_EVASION: &str = r#"
(() => {
    const origNow = performance.now.bind(performance);
    let offset = Math.random() * 0.05;
    performance.now = function() {
        offset += (Math.random() - 0.5) * 0.02;
        return origNow() + offset;
    };
})();
"#;

// ─────────────────────────────────────────────────────────────────────────────
// 5. window.chrome extended properties (.app, .webstore)
// Detection: Object.keys(chrome).length < 4 → bot
// ─────────────────────────────────────────────────────────────────────────────

pub const CHROME_EXTENDED_EVASION: &str = r#"
(() => {
    if (!window.chrome) window.chrome = {};
    if (!window.chrome.app) {
        window.chrome.app = {
            isInstalled: false,
            InstallState: {
                DISABLED: 'disabled',
                INSTALLED: 'installed',
                NOT_INSTALLED: 'not_installed'
            },
            RunningState: {
                CANNOT_RUN: 'cannot_run',
                READY_TO_RUN: 'ready_to_run',
                RUNNING: 'running'
            },
            getDetails: function() { return null; },
            getIsInstalled: function() { return false; },
            installState: function(cb) { if (cb) cb('not_installed'); },
            runningState: function() { return 'cannot_run'; }
        };
    }
    if (!window.chrome.webstore) {
        window.chrome.webstore = {
            onInstallStageChanged: { addListener: function() {} },
            onDownloadProgress: { addListener: function() {} }
        };
    }
})();
"#;

// ─────────────────────────────────────────────────────────────────────────────
// 6. Permissions API (full coverage, not just notifications)
// Detection: query('camera') etc. returns different in headless
// ─────────────────────────────────────────────────────────────────────────────

pub const PERMISSIONS_FULL_EVASION: &str = r#"
(() => {
    const origQuery = Permissions.prototype.query;
    Permissions.prototype.query = function(descriptor) {
        const name = descriptor.name || '';
        const promptPermissions = [
            'notifications', 'geolocation', 'camera', 'microphone',
            'clipboard-read', 'clipboard-write', 'payment-handler',
            'persistent-storage', 'midi', 'background-sync'
        ];
        if (promptPermissions.includes(name)) {
            return Promise.resolve({
                state: 'prompt',
                onchange: null,
                addEventListener: function() {},
                removeEventListener: function() {},
                dispatchEvent: function() { return true; }
            });
        }
        return origQuery.call(this, descriptor);
    };
})();
"#;

// ─────────────────────────────────────────────────────────────────────────────
// 7. speechSynthesis.getVoices() (empty in headless)
// Detection: if (getVoices().length === 0) → headless
// ─────────────────────────────────────────────────────────────────────────────

pub const SPEECH_SYNTHESIS_EVASION: &str = r#"
(() => {
    if (window.speechSynthesis) {
        const origGetVoices = speechSynthesis.getVoices.bind(speechSynthesis);
        speechSynthesis.getVoices = function() {
            const voices = origGetVoices();
            if (voices.length > 0) return voices;
            return [{
                default: true,
                lang: 'en-US',
                localService: true,
                name: 'Microsoft David - English (United States)',
                voiceURI: 'Microsoft David - English (United States)'
            }, {
                default: false,
                lang: 'en-US',
                localService: true,
                name: 'Microsoft Zira - English (United States)',
                voiceURI: 'Microsoft Zira - English (United States)'
            }];
        };
    }
})();
"#;

// ─────────────────────────────────────────────────────────────────────────────
// 8. MediaDevices.enumerateDevices() (empty in headless)
// Detection: if (devices.length === 0) → headless
// ─────────────────────────────────────────────────────────────────────────────

pub const MEDIA_DEVICES_EVASION: &str = r#"
(() => {
    if (navigator.mediaDevices && navigator.mediaDevices.enumerateDevices) {
        const origEnum = navigator.mediaDevices.enumerateDevices.bind(navigator.mediaDevices);
        navigator.mediaDevices.enumerateDevices = function() {
            return origEnum().then(devices => {
                if (devices.length > 0) return devices;
                return [
                    { deviceId: 'default', groupId: 'g1', kind: 'audioinput', label: '' },
                    { deviceId: 'comms', groupId: 'g2', kind: 'audiooutput', label: '' },
                    { deviceId: 'default', groupId: 'g3', kind: 'videoinput', label: '' }
                ];
            });
        };
    }
})();
"#;

// ─────────────────────────────────────────────────────────────────────────────
// 9. WebRTC leak prevention (critical for Tor)
// Detection: create RTCPeerConnection, harvest ICE candidates → real IP
// ─────────────────────────────────────────────────────────────────────────────

pub const WEBRTC_LEAK_PREVENTION: &str = r#"
(() => {
    // Block WebRTC from leaking real IP
    const origRTC = window.RTCPeerConnection || window.webkitRTCPeerConnection;
    if (origRTC) {
        const handler = {
            construct(target, args) {
                const config = args[0] || {};
                // Force all ICE traffic through proxy by removing STUN servers
                config.iceServers = [];
                config.iceTransportPolicy = 'relay';
                return new target(config);
            }
        };
        window.RTCPeerConnection = new Proxy(origRTC, handler);
        if (window.webkitRTCPeerConnection) {
            window.webkitRTCPeerConnection = window.RTCPeerConnection;
        }
    }
})();
"#;

// ─────────────────────────────────────────────────────────────────────────────
// 10. Battery API (spoof instead of delete)
// Detection: navigator.getBattery returning undefined looks suspicious
// ─────────────────────────────────────────────────────────────────────────────

pub const BATTERY_SPOOF_EVASION: &str = r#"
(() => {
    navigator.getBattery = function() {
        return Promise.resolve({
            charging: true,
            chargingTime: 0,
            dischargingTime: Infinity,
            level: 0.85 + Math.random() * 0.15,
            addEventListener: function() {},
            removeEventListener: function() {},
            dispatchEvent: function() { return true; },
            onchargingchange: null,
            onchargingtimechange: null,
            ondischargingtimechange: null,
            onlevelchange: null
        });
    };
})();
"#;

// ─────────────────────────────────────────────────────────────────────────────
// 11. Iframe contentWindow detection bypass
// Detection: checking if iframe.contentWindow.chrome exists
// ─────────────────────────────────────────────────────────────────────────────

pub const IFRAME_EVASION: &str = r#"
(() => {
    const origCreate = document.createElement.bind(document);
    document.createElement = function(tag) {
        const el = origCreate(tag);
        if (tag.toLowerCase() === 'iframe') {
            const origAppend = Element.prototype.appendChild;
            const origGet = Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype, 'contentWindow');
            // Ensure chrome object exists in iframes too
            el.addEventListener('load', () => {
                try {
                    if (el.contentWindow && !el.contentWindow.chrome) {
                        el.contentWindow.chrome = window.chrome;
                    }
                } catch(e) {}
            }, { once: false });
        }
        return el;
    };
})();
"#;

// ─────────────────────────────────────────────────────────────────────────────
// 12. Client Hints generation (Sec-CH-UA headers)
// These must match the User-Agent for consistency
// ─────────────────────────────────────────────────────────────────────────────

pub fn client_hints_script(profile: &StealthProfile) -> String {
    // Extract Chrome version from UA
    let chrome_ver = profile.user_agent
        .split("Chrome/")
        .nth(1)
        .and_then(|s| s.split('.').next())
        .unwrap_or("132");

    let platform = if profile.platform.contains("Mac") {
        "macOS"
    } else if profile.platform.contains("Linux") {
        "Linux"
    } else {
        "Windows"
    };

    let mobile = if profile.max_touch_points > 0 { "true" } else { "false" };

    format!(
        r#"
(() => {{
    // Override navigator.userAgentData (Client Hints JS API)
    if (!navigator.userAgentData || navigator.userAgentData.brands.length === 0) {{
        const uaData = {{
            brands: [
                {{ brand: "Google Chrome", version: "{chrome_ver}" }},
                {{ brand: "Chromium", version: "{chrome_ver}" }},
                {{ brand: "Not_A Brand", version: "24" }}
            ],
            mobile: {mobile},
            platform: "{platform}",
            getHighEntropyValues: function(hints) {{
                return Promise.resolve({{
                    architecture: "x86",
                    bitness: "64",
                    brands: this.brands,
                    fullVersionList: [
                        {{ brand: "Google Chrome", version: "{chrome_ver}.0.0.0" }},
                        {{ brand: "Chromium", version: "{chrome_ver}.0.0.0" }},
                        {{ brand: "Not_A Brand", version: "24.0.0.0" }}
                    ],
                    mobile: this.mobile,
                    model: "",
                    platform: this.platform,
                    platformVersion: "10.0.0",
                    uaFullVersion: "{chrome_ver}.0.0.0",
                    wow64: false
                }});
            }},
            toJSON: function() {{
                return {{ brands: this.brands, mobile: this.mobile, platform: this.platform }};
            }}
        }};
        Object.defineProperty(navigator, 'userAgentData', {{
            get: () => uaData,
            configurable: true
        }});
    }}
}})();
"#
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// 13. Intl.DateTimeFormat timezone consistency
// Detection: Intl timezone must match Emulation.setTimezoneOverride
// ─────────────────────────────────────────────────────────────────────────────

pub fn timezone_consistency_script(profile: &StealthProfile) -> String {
    let tz = &profile.timezone;
    format!(
        r#"
(() => {{
    // Ensure Intl.DateTimeFormat resolves to the correct timezone
    const origDTF = Intl.DateTimeFormat;
    Intl.DateTimeFormat = function(locale, options) {{
        if (!options || !options.timeZone) {{
            options = Object.assign({{}}, options, {{ timeZone: '{tz}' }});
        }}
        return new origDTF(locale, options);
    }};
    Intl.DateTimeFormat.prototype = origDTF.prototype;
    Intl.DateTimeFormat.supportedLocalesOf = origDTF.supportedLocalesOf;

    // Also patch Date.prototype.getTimezoneOffset for consistency
    // This is the offset in minutes from UTC
    const tzOffsets = {{
        'America/New_York': 300,    // UTC-5 (EST) / 240 (EDT)
        'America/Chicago': 360,      // UTC-6 (CST)
        'America/Los_Angeles': 480,  // UTC-8 (PST)
        'UTC': 0,
        'Europe/London': 0,
        'Europe/Berlin': -60,
        'Asia/Tokyo': -540,
    }};
    const expectedOffset = tzOffsets['{tz}'];
    if (expectedOffset !== undefined) {{
        Date.prototype.getTimezoneOffset = function() {{ return expectedOffset; }};
    }}
}})();
"#
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// Combined V2 injection — all 13 evasions as one script
// ─────────────────────────────────────────────────────────────────────────────

/// Generate the combined V2 stealth script for a given profile.
/// Should be injected AFTER V1 stealth scripts.
pub fn stealth_v2_script(profile: &StealthProfile) -> String {
    let mut script = String::with_capacity(16384);
    script.push_str("// ═══ Tallow Stealth V2 — Anti-Detection Engine ═══\n");
    script.push_str("(function() { 'use strict';\n");

    // 1. navigator.connection
    script.push_str(CONNECTION_EVASION);
    // 2. Screen dimensions + outerWidth/Height
    script.push_str(&screen_dimensions_script(profile));
    // 3. performance.memory
    script.push_str(PERFORMANCE_MEMORY_EVASION);
    // 4. performance.now() timing noise
    script.push_str(PERFORMANCE_TIMING_EVASION);
    // 5. chrome.app + chrome.webstore
    script.push_str(CHROME_EXTENDED_EVASION);
    // 6. Permissions API full coverage
    script.push_str(PERMISSIONS_FULL_EVASION);
    // 7. speechSynthesis voices
    script.push_str(SPEECH_SYNTHESIS_EVASION);
    // 8. MediaDevices
    script.push_str(MEDIA_DEVICES_EVASION);
    // 9. WebRTC leak prevention
    script.push_str(WEBRTC_LEAK_PREVENTION);
    // 10. Battery API spoof
    script.push_str(BATTERY_SPOOF_EVASION);
    // 11. Iframe contentWindow
    script.push_str(IFRAME_EVASION);
    // 12. Client Hints (Sec-CH-UA)
    script.push_str(&client_hints_script(profile));
    // 13. Timezone consistency
    script.push_str(&timezone_consistency_script(profile));

    script.push_str("})();\n");
    script
}

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stealth_v2_contains_all_evasions() {
        let p = StealthProfile::chrome_windows();
        let script = stealth_v2_script(&p);
        assert!(script.contains("navigator.connection"));
        assert!(script.contains("outerWidth"));
        assert!(script.contains("outerHeight"));
        assert!(script.contains("performance.memory"));
        assert!(script.contains("performance.now"));
        assert!(script.contains("chrome.app"));
        assert!(script.contains("chrome.webstore"));
        assert!(script.contains("Permissions.prototype.query"));
        assert!(script.contains("speechSynthesis"));
        assert!(script.contains("enumerateDevices"));
        assert!(script.contains("RTCPeerConnection"));
        assert!(script.contains("getBattery"));
        assert!(script.contains("userAgentData"));
        assert!(script.contains("getTimezoneOffset"));
    }

    #[test]
    fn screen_dimensions_match_viewport() {
        let p = StealthProfile::chrome_windows();
        let script = screen_dimensions_script(&p);
        assert!(script.contains("1920")); // viewport width
        assert!(script.contains("1080")); // viewport height
        assert!(script.contains("1936")); // outerWidth = 1920 + 16
    }

    #[test]
    fn client_hints_extracts_chrome_version() {
        let p = StealthProfile::chrome_windows();
        let script = client_hints_script(&p);
        assert!(script.contains("132")); // Chrome version from UA
        assert!(script.contains("Windows")); // Platform
    }

    #[test]
    fn timezone_consistency_has_offset() {
        let p = StealthProfile::chrome_windows();
        let script = timezone_consistency_script(&p);
        assert!(script.contains("America/New_York"));
        assert!(script.contains("getTimezoneOffset"));
    }

    #[test]
    fn webrtc_forces_relay_only() {
        assert!(WEBRTC_LEAK_PREVENTION.contains("iceTransportPolicy"));
        assert!(WEBRTC_LEAK_PREVENTION.contains("relay"));
        assert!(WEBRTC_LEAK_PREVENTION.contains("iceServers"));
    }

    #[test]
    fn battery_returns_promise_not_undefined() {
        assert!(BATTERY_SPOOF_EVASION.contains("Promise.resolve"));
        assert!(BATTERY_SPOOF_EVASION.contains("charging: true"));
        assert!(BATTERY_SPOOF_EVASION.contains("level:"));
    }

    #[test]
    fn connection_has_4g() {
        assert!(CONNECTION_EVASION.contains("effectiveType"));
        assert!(CONNECTION_EVASION.contains("4g"));
        assert!(CONNECTION_EVASION.contains("downlink"));
    }
}
