use anyhow::{anyhow, Result};
use solana_client::nonblocking::rpc_client::RpcClient;
use solana_program::pubkey;
use solana_sdk::pubkey::Pubkey;
use std::{str::FromStr, time::Duration};

const METADATA_PROGRAM: Pubkey = pubkey!("metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s");

#[derive(Debug, Clone, Default)]
pub struct Metadata {
    pub name: Option<String>,
    pub symbol: Option<String>,
    pub uri: Option<String>,
}

pub fn metadata_pda(mint: &Pubkey) -> Pubkey {
    let (pda, _) = Pubkey::find_program_address(
        &[
            b"metadata",
            METADATA_PROGRAM.as_ref(),
            mint.as_ref(),
        ],
        &METADATA_PROGRAM,
    );
    pda
}

pub async fn fetch(rpc: &RpcClient, mint: &str) -> Result<Option<Metadata>> {
    let mint_pk = Pubkey::from_str(mint)?;
    let pda = metadata_pda(&mint_pk);

    let mut attempt = 0;
    let mut delay = Duration::from_millis(200);
    loop {
        match rpc.get_account_data(&pda).await {
            Ok(bytes) => {
                return Ok(Some(decode(&bytes)?));
            }
            Err(_) if attempt < 2 => {
                attempt += 1;
                tokio::time::sleep(delay).await;
                delay *= 2;
            }
            Err(_) => return Ok(None),
        }
    }
}

fn decode(data: &[u8]) -> Result<Metadata> {
    if data.len() < 1 + 32 + 32 + 4 {
        return Err(anyhow!("metadata account too short"));
    }
    let mut offset = 1 + 32 + 32;
    let name = read_string(data, &mut offset)?;
    let symbol = read_string(data, &mut offset)?;
    let uri = read_string(data, &mut offset)?;
    Ok(Metadata {
        name: Some(name).filter(|s| !s.is_empty()),
        symbol: Some(symbol).filter(|s| !s.is_empty()),
        uri: Some(uri).filter(|s| !s.is_empty()),
    })
}

fn read_string(data: &[u8], offset: &mut usize) -> Result<String> {
    if *offset + 4 > data.len() {
        return Err(anyhow!("oob string len"));
    }
    let len =
        u32::from_le_bytes([data[*offset], data[*offset + 1], data[*offset + 2], data[*offset + 3]])
            as usize;
    *offset += 4;
    if *offset + len > data.len() {
        return Err(anyhow!("oob string body"));
    }
    let raw = &data[*offset..*offset + len];
    *offset += len;
    let s = String::from_utf8_lossy(raw)
        .trim_end_matches('\0')
        .trim()
        .to_string();
    Ok(s)
}
