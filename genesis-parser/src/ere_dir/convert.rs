// Copyright 2026 Sonic Operations Ltd
// This file is part of the Bertha testing infrastructure for Sonic.
//
// Bertha is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// Bertha is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with Bertha. If not, see <http://www.gnu.org/licenses/>.

use alloy_consensus::{
    BlockBody, Eip658Value, EthereumTxEnvelope, Header, TxEip4844Variant, TxType,
};
use alloy_eips::{eip2930::AccessList, eip7702::SignedAuthorization};
use bertha_types::{
    AccessListEntry, Block, Log, OmmerHeader, PostStateOrStatus, SetCodeAuthorization, Transaction,
    TransactionReceipt, TransactionType, U256, Withdrawal,
};
use reth_era::{
    common::decode::DecodeCompressedRlp,
    ere::types::execution::{BlockTuple, SlimReceipt},
};

use crate::Error;

/// Converts a [`TxType`] to a [`TransactionType`].
fn convert_tx_type(tx_type: TxType) -> TransactionType {
    match tx_type {
        TxType::Legacy => TransactionType::Legacy,
        TxType::Eip2930 => TransactionType::AccessList,
        TxType::Eip1559 => TransactionType::DynamicFee,
        TxType::Eip4844 => TransactionType::Blob,
        TxType::Eip7702 => TransactionType::SetCode,
    }
}

/// Converts an [`AccessList`] to a [`Vec<AccessListEntry>`].
fn convert_access_list(access_list: &AccessList) -> Vec<AccessListEntry> {
    access_list
        .0
        .iter()
        .map(|item| AccessListEntry {
            address: item.address.0.0,
            storage_keys: item.storage_keys.iter().map(|k| k.0).collect(),
        })
        .collect()
}

/// Converts a list of [`SignedAuthorization`] to a list of [`SetCodeAuthorization`].
fn convert_authorization_list(
    authorization_list: &[SignedAuthorization],
) -> Vec<SetCodeAuthorization> {
    authorization_list
        .iter()
        .map(|a| SetCodeAuthorization {
            chain_id: U256::from_le_bytes(a.chain_id().to_le_bytes()),
            address: a.address.0.0,
            nonce: a.nonce,
            y_parity: a.y_parity(),
            r: U256::from_le_bytes(a.r().to_le_bytes()),
            s: U256::from_le_bytes(a.s().to_le_bytes()),
        })
        .collect()
}

/// Converts an [`EthereumTxEnvelope<TxEip4844Variant>`] to a [`Transaction`].
fn convert_transaction(transaction: EthereumTxEnvelope<TxEip4844Variant>) -> Transaction {
    match transaction {
        EthereumTxEnvelope::Legacy(signed) => {
            let sig = signed.signature();
            let tx = signed.tx();

            // EIP-155
            let y_parity = if let Some(chain_id) = tx.chain_id {
                sig.v() as u64 + chain_id * 2 + 35
            } else {
                sig.v() as u64 + 27
            };
            Transaction {
                transaction_type: TransactionType::Legacy,
                chain_id: tx.chain_id.unwrap_or_default().into(),
                nonce: tx.nonce,
                gas_price: tx.gas_price.into(),
                gas_limit: tx.gas_limit,
                to: tx.to.into_to().map(|to| to.0.0),
                value: U256::from_le_bytes(tx.value.to_le_bytes()),
                data: tx.input.to_vec(),
                access_list: Vec::default(),
                max_fee_per_gas: U256::default(),
                max_priority_fee_per_gas: U256::default(),
                blob_versioned_hashes: Vec::default(),
                max_fee_per_blob_gas: U256::default(),
                authorization_list: Vec::default(),
                y_parity: y_parity.into(),
                r: U256::from_le_bytes(sig.r().to_le_bytes()),
                s: U256::from_le_bytes(sig.s().to_le_bytes()),
            }
        }
        EthereumTxEnvelope::Eip2930(signed) => {
            let sig = signed.signature();
            let tx = signed.tx();
            Transaction {
                transaction_type: TransactionType::AccessList,
                chain_id: tx.chain_id.into(),
                nonce: tx.nonce,
                gas_price: tx.gas_price.into(),
                gas_limit: tx.gas_limit,
                to: tx.to.into_to().map(|to| to.0.0),
                value: U256::from_le_bytes(tx.value.to_le_bytes()),
                data: tx.input.to_vec(),
                access_list: convert_access_list(&tx.access_list),
                max_fee_per_gas: U256::default(),
                max_priority_fee_per_gas: U256::default(),
                blob_versioned_hashes: Vec::default(),
                max_fee_per_blob_gas: U256::default(),
                authorization_list: Vec::default(),
                y_parity: sig.v().into(),
                r: U256::from_le_bytes(sig.r().to_le_bytes()),
                s: U256::from_le_bytes(sig.s().to_le_bytes()),
            }
        }
        EthereumTxEnvelope::Eip1559(signed) => {
            let sig = signed.signature();
            let tx = signed.tx();
            Transaction {
                transaction_type: TransactionType::DynamicFee,
                chain_id: tx.chain_id.into(),
                nonce: tx.nonce,
                gas_price: U256::default(),
                gas_limit: tx.gas_limit,
                to: tx.to.into_to().map(|to| to.0.0),
                value: U256::from_le_bytes(tx.value.to_le_bytes()),
                data: tx.input.to_vec(),
                access_list: convert_access_list(&tx.access_list),
                max_fee_per_gas: tx.max_fee_per_gas.into(),
                max_priority_fee_per_gas: tx.max_priority_fee_per_gas.into(),
                blob_versioned_hashes: Vec::default(),
                max_fee_per_blob_gas: U256::default(),
                authorization_list: Vec::default(),
                y_parity: sig.v().into(),
                r: U256::from_le_bytes(sig.r().to_le_bytes()),
                s: U256::from_le_bytes(sig.s().to_le_bytes()),
            }
        }
        EthereumTxEnvelope::Eip4844(signed) => {
            let sig = signed.signature();
            let tx = signed.tx();
            let tx = match tx {
                TxEip4844Variant::TxEip4844(tx) => tx,
                TxEip4844Variant::TxEip4844WithSidecar(tx) => tx.tx(),
            };
            Transaction {
                transaction_type: TransactionType::Blob,
                chain_id: tx.chain_id.into(),
                nonce: tx.nonce,
                gas_price: U256::default(),
                gas_limit: tx.gas_limit,
                to: Some(tx.to.0.0),
                value: U256::from_le_bytes(tx.value.to_le_bytes()),
                data: tx.input.to_vec(),
                access_list: convert_access_list(&tx.access_list),
                max_fee_per_gas: tx.max_fee_per_gas.into(),
                max_priority_fee_per_gas: tx.max_priority_fee_per_gas.into(),
                blob_versioned_hashes: tx.blob_versioned_hashes.iter().map(|h| h.0).collect(),
                max_fee_per_blob_gas: tx.max_fee_per_blob_gas.into(),
                authorization_list: Vec::default(),
                y_parity: sig.v().into(),
                r: U256::from_le_bytes(sig.r().to_le_bytes()),
                s: U256::from_le_bytes(sig.s().to_le_bytes()),
            }
        }
        EthereumTxEnvelope::Eip7702(signed) => {
            let sig = signed.signature();
            let tx = signed.tx();
            Transaction {
                transaction_type: TransactionType::SetCode,
                chain_id: tx.chain_id.into(),
                nonce: tx.nonce,
                gas_price: U256::default(),
                gas_limit: tx.gas_limit,
                to: Some(tx.to.0.0),
                value: U256::from_le_bytes(tx.value.to_le_bytes()),
                data: tx.input.to_vec(),
                access_list: convert_access_list(&tx.access_list),
                max_fee_per_gas: tx.max_fee_per_gas.into(),
                max_priority_fee_per_gas: tx.max_priority_fee_per_gas.into(),
                blob_versioned_hashes: Vec::default(),
                max_fee_per_blob_gas: U256::default(),
                authorization_list: convert_authorization_list(&tx.authorization_list),
                y_parity: sig.v().into(),
                r: U256::from_le_bytes(sig.r().to_le_bytes()),
                s: U256::from_le_bytes(sig.s().to_le_bytes()),
            }
        }
    }
}

/// Converts a [`SlimReceipt`] to a [`TransactionReceipt`].
fn convert_slim_receipt(receipt: SlimReceipt) -> TransactionReceipt {
    let transaction_type = convert_tx_type(receipt.tx_type);
    TransactionReceipt {
        transaction_type,
        post_state_or_status: match receipt.status {
            Eip658Value::Eip658(s) => PostStateOrStatus::Status(s as u64),
            Eip658Value::PostState(state) => PostStateOrStatus::PostState(state.0),
        },
        cumulative_gas_used: receipt.cumulative_gas_used,
        logs: receipt
            .logs
            .into_iter()
            .map(|log| Log {
                address: log.address.0.0,
                topics: log.data.topics().iter().map(|t| t.0).collect(),
                data: log.data.data.to_vec(),
            })
            .collect(),
    }
}

/// Converts an ere [`BlockTuple`] to a [`Block`].
pub fn convert_block(block: &BlockTuple) -> Result<Block, Error> {
    let header: Header = block.header.decode()?;
    let body = block
        .body
        .decode::<BlockBody<EthereumTxEnvelope<TxEip4844Variant>>>()?;
    let transactions = body
        .transactions
        .into_iter()
        .map(convert_transaction)
        .collect();
    let ommer_headers = body
        .ommers
        .iter()
        .map(|h| OmmerHeader {
            beneficiary: h.beneficiary.0.0,
            number: h.number,
        })
        .collect();
    let withdrawals = body
        .withdrawals
        .map(|ws| {
            ws.into_iter()
                .map(|w| Withdrawal {
                    index: w.index,
                    validator_index: w.validator_index,
                    address: w.address.0.0,
                    amount: w.amount,
                })
                .collect()
        })
        .unwrap_or_default();
    let receipts = block
        .receipts
        .as_ref()
        .map(|compressed| {
            compressed
                .decode_receipts()
                .map(|receipts| receipts.into_iter().map(convert_slim_receipt).collect())
        })
        .transpose()?
        .unwrap_or_default();

    Ok(Block {
        parent_hash: header.parent_hash.0,
        ommers_hash: header.ommers_hash.0,
        beneficiary: header.beneficiary.0.0,
        state_root: header.state_root.0,
        difficulty: u64::from_le_bytes(header.difficulty.as_le_slice()[..8].try_into().unwrap()),
        number: header.number,
        gas_limit: header.gas_limit,
        timestamp: header.timestamp,
        extra_data: header.extra_data.0.to_vec(),
        prev_randao: header.mix_hash.0,
        nonce: header.nonce.0,
        transactions,
        receipts,
        base_fee_per_gas: header.base_fee_per_gas.map(U256::from),
        withdrawals_root: header.withdrawals_root.map(|w| w.0),
        withdrawals,
        blob_gas_used: header.blob_gas_used,
        excess_blob_gas: header.excess_blob_gas,
        parent_beacon_block_root: header.parent_beacon_block_root.map(|r| r.0),
        requests_hash: header.requests_hash.map(|h| h.0),
        ommer_headers,
        verkle_state_root: None,
        binary_state_root: None,
    })
}

#[cfg(test)]
mod tests {
    use alloy_consensus::{ReceiptEnvelope, SignableTransaction, TxEip1559, proofs};
    use alloy_eips::eip4895;
    use alloy_primitives::{self as primitives, Address, B256, Signature};
    use bertha_types::compute_root_hash;
    use reth_era::ere::types::execution::{
        CompressedBody, CompressedHeader, CompressedSlimReceipts,
    };

    use super::*;

    #[test]
    fn convert_block_preserves_block_hash_withdrawals_and_ommers() {
        let transaction = TxEip1559 {
            chain_id: 1,
            nonce: 2,
            gas_limit: 3,
            max_fee_per_gas: 4,
            max_priority_fee_per_gas: 5,
            to: Address::repeat_byte(6).into(),
            value: primitives::U256::from(7),
            input: vec![8].into(),
            ..Default::default()
        };
        let signature = Signature::new(primitives::U256::from(9), primitives::U256::from(10), true);
        let transactions: Vec<EthereumTxEnvelope<TxEip4844Variant>> =
            vec![transaction.into_signed(signature).into()];
        let receipt = SlimReceipt {
            tx_type: TxType::Eip1559,
            status: true.into(),
            cumulative_gas_used: 14,
            logs: vec![primitives::Log::new_unchecked(
                Address::repeat_byte(11),
                vec![B256::repeat_byte(12)],
                vec![13].into(),
            )],
        };
        let receipt_with_bloom = ReceiptEnvelope::from(receipt.clone());
        let withdrawals = vec![eip4895::Withdrawal {
            index: 15,
            validator_index: 16,
            address: Address::repeat_byte(17),
            amount: 18,
        }];
        let ommer = Header {
            beneficiary: Address::repeat_byte(19),
            number: 20,
            ..Default::default()
        };
        let header = Header {
            parent_hash: B256::repeat_byte(21),
            ommers_hash: B256::repeat_byte(22),
            beneficiary: Address::repeat_byte(23),
            state_root: B256::repeat_byte(24),
            transactions_root: proofs::calculate_transaction_root(&transactions),
            receipts_root: proofs::calculate_receipt_root(&[&receipt_with_bloom]),
            logs_bloom: *receipt_with_bloom.logs_bloom(),
            difficulty: primitives::U256::from(25),
            number: 26,
            gas_limit: 27,
            gas_used: 14,
            timestamp: 28,
            extra_data: vec![29].into(),
            mix_hash: B256::repeat_byte(30),
            nonce: [31; 8].into(),
            base_fee_per_gas: Some(32),
            withdrawals_root: Some(proofs::calculate_withdrawals_root(&withdrawals)),
            blob_gas_used: Some(33),
            excess_blob_gas: Some(34),
            parent_beacon_block_root: Some(B256::repeat_byte(35)),
            requests_hash: Some(B256::repeat_byte(36)),
            ..Default::default()
        };
        let body = BlockBody {
            transactions,
            ommers: vec![ommer],
            withdrawals: Some(withdrawals.into()),
        };
        let tuple = BlockTuple::new(
            CompressedHeader::from_header(&header).unwrap(),
            CompressedBody::from_body(&body).unwrap(),
        )
        .with_receipts(CompressedSlimReceipts::from_receipts(&[receipt]).unwrap());

        let block = convert_block(&tuple).unwrap();
        assert_eq!(block.to_header().compute_hash(), header.hash_slow().0);
        assert_eq!(
            Some(compute_root_hash(&block.withdrawals)),
            block.withdrawals_root
        );
        assert_eq!(
            block.ommer_headers,
            [OmmerHeader {
                beneficiary: [19; 20],
                number: 20
            }]
        );
    }
}
