use alloy::primitives::{Address, keccak256};

/// Maximum length for ENS name before truncation (excluding TLD)
const MAX_ENS_LENGTH: usize = 24;

/// Format an ENS name for display
///
/// Truncates names longer than 24 characters (before the TLD).
/// Preserves the TLD suffix (.eth, .xyz, etc.).
///
/// # Examples
///
/// ```rust,ignore
/// assert_eq!(format_ens("vitalik.eth"), "vitalik.eth");
/// assert_eq!(format_ens("averylongsubdomain.rainbow.eth"), "averylongsub….eth");
/// ```
pub fn format_ens(name: &str) -> String {
    // Find the TLD (last dot and everything after)
    if let Some(last_dot) = name.rfind('.') {
        let prefix = &name[..last_dot];
        let tld = &name[last_dot..]; // includes the dot

        if prefix.len() > MAX_ENS_LENGTH {
            // Truncate prefix, keep TLD
            format!("{}…{}", &prefix[..MAX_ENS_LENGTH], tld)
        } else {
            name.to_string()
        }
    } else {
        // No TLD found, just return as-is
        name.to_string()
    }
}

/// Color palette for emoji avatars (matches RainbowKit's colors)
const AVATAR_COLORS: [&str; 23] = [
    "#FC5C54", // red
    "#FFD95A", // yellow
    "#E95D72", // pink
    "#6A87C8", // blue
    "#5FD0F3", // cyan
    "#75C06B", // green
    "#FFDD86", // light yellow
    "#5FC6D4", // teal
    "#FF949A", // light pink
    "#FF8024", // orange
    "#D69555", // tan
    "#6D7DDC", // purple
    "#8CD15D", // lime
    "#FFB758", // gold
    "#F29876", // coral
    "#9CA3AF", // gray
    "#C5CBDD", // light gray
    "#81A8EE", // light blue
    "#E0A4E0", // lavender
    "#8BDFCE", // mint
    "#F0B4B4", // blush
    "#C8E4B8", // sage
    "#B8C9E8", // periwinkle
];

/// Emojis for avatar fallback (matches RainbowKit's emoji set)
const AVATAR_EMOJIS: [&str; 36] = [
    "🌶", "🤑", "🐙", "🫐", "🐳", "🤖", "🦄", "🐵", "👽", "🌵",
    "🎃", "🐲", "🌞", "🐟", "🐯", "🦁", "🐼", "🐧", "🦊", "🐸",
    "🍀", "🌈", "🔥", "⭐", "💎", "🚀", "💡", "🎵", "🎨", "🏆",
    "🎯", "🎪", "🎭", "🌸", "🍄", "🌻",
];

/// Get a deterministic emoji and background color for an address
///
/// Uses a hash-based approach to assign consistent emoji/color combinations
/// to addresses, matching RainbowKit's behavior.
///
/// # Returns
/// Tuple of (emoji, background_color)
pub fn emoji_avatar_for_address(address: &Address) -> (&'static str, &'static str) {
    let hash = keccak256(address.as_slice());

    // Use first byte for color index, second byte for emoji index
    let color_index = (hash[0] as usize) % AVATAR_COLORS.len();
    let emoji_index = (hash[1] as usize) % AVATAR_EMOJIS.len();

    (AVATAR_EMOJIS[emoji_index], AVATAR_COLORS[color_index])
}

/// Abbreviate ETH balance for display
///
/// Uses dynamic precision based on the size of the number:
/// - < 1: Show 3 decimals (e.g., "0.123")
/// - 1-100: Show 2 decimals (e.g., "42.12")
/// - 100-10k: Show whole number with commas (e.g., "1,234")
/// - 10k+: Abbreviate with units (k, m, b, t) (e.g., "1.2m")
pub fn abbreviate_balance(balance: f64) -> String {
    if balance < 0.001 {
        if balance == 0.0 {
            "0".to_string()
        } else {
            "<0.001".to_string()
        }
    } else if balance < 1.0 {
        format!("{:.3}", balance)
    } else if balance < 100.0 {
        format!("{:.2}", balance)
    } else if balance < 10_000.0 {
        format!("{:.0}", balance)
    } else if balance < 1_000_000.0 {
        format!("{:.1}k", balance / 1_000.0)
    } else if balance < 1_000_000_000.0 {
        format!("{:.1}m", balance / 1_000_000.0)
    } else if balance < 1_000_000_000_000.0 {
        format!("{:.1}b", balance / 1_000_000_000.0)
    } else {
        format!("{:.1}t", balance / 1_000_000_000_000.0)
    }
}

/// Format an Ethereum address for display
///
/// Truncates the address to show first 6 and last 4 characters (including 0x prefix).
/// Example: 0x1234567890abcdef... -> 0x1234...cdef
///
/// This matches the original NexumKit's address formatting behavior.
pub fn format_address(address: &Address) -> String {
    let addr_str = format!("{:?}", address);

    if addr_str.len() <= 10 {
        return addr_str;
    }

    format!("{}...{}", &addr_str[0..6], &addr_str[addr_str.len()-4..])
}

/// Format a balance for display
///
/// Converts a raw balance (in wei) to a decimal representation with the given decimals.
/// Shows up to 4 decimal places.
///
/// # Arguments
///
/// * `balance` - The balance in the smallest unit (e.g., wei for ETH)
/// * `decimals` - Number of decimal places for the token (18 for ETH, 6 for USDC, etc.)
///
/// # Example
///
/// ```rust
/// use nexumkit::utils::format_balance;
///
/// // 1.5 ETH (1500000000000000000 wei)
/// let formatted = format_balance(1_500_000_000_000_000_000, 18);
/// assert_eq!(formatted, "1.5000");
/// ```
pub fn format_balance(balance: u128, decimals: u8) -> String {
    if balance == 0 {
        return "0.0000".to_string();
    }

    let divisor = 10u128.pow(decimals as u32);
    let whole = balance / divisor;
    let fractional = balance % divisor;

    // Calculate fractional part with 4 decimal places
    let fractional_display = fractional / (divisor / 10_000);

    format!("{}.{:04}", whole, fractional_display)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_address() {
        let address: Address = "0x1234567890abcdef1234567890abcdef12345678".parse().unwrap();
        let formatted = format_address(&address);
        assert_eq!(formatted, "0x1234...5678");
    }

    #[test]
    fn test_format_balance() {
        // 1.5 ETH
        assert_eq!(format_balance(1_500_000_000_000_000_000, 18), "1.5000");

        // 0.1234 ETH
        assert_eq!(format_balance(123_400_000_000_000_000, 18), "0.1234");

        // 1000 USDC (6 decimals)
        assert_eq!(format_balance(1_000_000_000, 6), "1000.0000");

        // Zero balance
        assert_eq!(format_balance(0, 18), "0.0000");
    }
}
