use solana_program::pubkey;
use solana_sdk::pubkey::Pubkey;

pub const RPC_WS_URL: &str = "wss://api.mainnet-beta.solana.com";
pub const RPC_HTTP_URL: &str = "https://api.mainnet-beta.solana.com";

pub const TOKEN_PROGRAM: Pubkey = pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
pub const TOKEN_2022_PROGRAM: Pubkey = pubkey!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");

#[allow(dead_code)]
pub const WSOL: Pubkey = pubkey!("So11111111111111111111111111111111111111112");

pub const LAUNCHPAD_PROGRAMS: &[Pubkey] = &[
    pubkey!("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"),
    pubkey!("pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"),
];

pub const LP_PROGRAMS: &[Pubkey] = &[
    pubkey!("675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8"),
    pubkey!("CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C"),
    pubkey!("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK"),
    pubkey!("whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc"),
    pubkey!("LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo"),
    pubkey!("Eo7WjKq67rjJQSZxS6z3YkapzY3eMj6Xy8X5EQVn5UaB"),
    pubkey!("dbcij3LWUppWqq96dh6gJWwBifmcGfLSB5D4DuSMaqN"),
    pubkey!("pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"),
    pubkey!("REALQqNEomY6cQGZJUGwywTBD2UmDT32rZcNnfxQ5N2"),
];

pub const WORKER_COUNT: usize = 4;
pub const CHANNEL_CAPACITY: usize = 256;

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub enum LogMode {
    AlertsOnly,
    All,
}

pub const LOG_MODE: LogMode = LogMode::All;
