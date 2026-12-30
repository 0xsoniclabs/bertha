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

package replay

import (
	"iter"
	"math/big"

	"github.com/0xsoniclabs/bertha/blockdb"
	"github.com/0xsoniclabs/bertha/utils"
	"github.com/0xsoniclabs/sonic/opera"
	"github.com/ethereum/go-ethereum/core/types"
	"github.com/ethereum/go-ethereum/params"
)

// sepoliaChainConfig and hoodiChainConfig are geth's configs with the Amsterdam
// time, which the geth version used by Sonic does not schedule yet.
var (
	sepoliaChainConfig = withAmsterdamTime(*params.SepoliaChainConfig, 1791294816)
	hoodiChainConfig   = withAmsterdamTime(*params.HoodiChainConfig, 1797361944)
)

func withAmsterdamTime(cfg params.ChainConfig, time uint64) *params.ChainConfig {
	cfg.AmsterdamTime = &time
	return &cfg
}

// ethereumChainConfigMap maps chain IDs of Ethereum networks to their corresponding chain configurations.
var ethereumChainConfigMap = map[uint64]*params.ChainConfig{
	params.MainnetChainConfig.ChainID.Uint64(): params.MainnetChainConfig,
	sepoliaChainConfig.ChainID.Uint64():        sepoliaChainConfig,
	params.HoleskyChainConfig.ChainID.Uint64(): params.HoleskyChainConfig,
	hoodiChainConfig.ChainID.Uint64():          hoodiChainConfig,
}

// isEthereum checks if the given chain ID corresponds to a known Ethereum chain.
func isEthereum(chainID uint64) bool {
	_, exists := ethereumChainConfigMap[chainID]
	return exists
}

// getEthereumChainConfigAndRules returns the config of the given Ethereum chain
// and the rules holding the upgrades in effect at the given block.
func getEthereumChainConfigAndRules(block *types.Block, chainID uint64) (*params.ChainConfig, opera.Rules) {
	cfg := ethereumChainConfigMap[chainID]
	rules := cfg.Rules(block.Number(), true, block.Time())
	return cfg, opera.Rules{Upgrades: opera.Upgrades{
		Berlin: rules.IsBerlin,
		London: rules.IsLondon,
		Llr:    false,

		Sonic:   rules.IsCancun,
		Allegro: rules.IsPrague,
		Brio:    rules.IsOsaka,

		SingleProposerBlockFormation: false,
		GasSubsidies:                 false,
		TransactionBundles:           false,
	}}
}

// endBeforeAmsterdam ends the given blocks of an Ethereum chain before the first
// block of the Amsterdam fork, which is not supported, so that the replay of the
// blocks before it finishes successfully.
func endBeforeAmsterdam(blocks iter.Seq2[*blockdb.Block, error], chainID uint64, logger utils.Logger) iter.Seq2[*blockdb.Block, error] {
	chainConfig := ethereumChainConfigMap[chainID]
	return func(yield func(*blockdb.Block, error) bool) {
		for block, err := range blocks {
			if err == nil && chainConfig.IsAmsterdam(new(big.Int).SetUint64(block.Number), block.Timestamp) {
				logger.Warn("Ending replay before the first block of the unsupported Amsterdam fork", "block", block.Number, "timestamp", block.Timestamp)
				return
			}
			if !yield(block, err) {
				return
			}
		}
	}
}
