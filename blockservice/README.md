# Block Service

The block service allows to manage, transfer and retrieve block datasets for Ethereum-compatible blockchains in bulk.

## Dependencies

- The [`protoc` protobuf compiler](https://protobuf.dev/installation/) (tested with version 3.21.12, the default on Ubuntu 26.04)
- [RocksDB](https://rocksdb.org/) (tested with version 9.11, the default on Ubuntu 26.04)
- [Clang](https://clang.llvm.org/get_started.html) for generating the RocksDB Rust bindings

## Installation

On Ubuntu 26.04, run

```
sudo apt-get install librocksdb-dev protobuf-compiler clang
```

## Usage

```sh
$ cargo run --release -- --help
Block Service

Usage: blockservice [OPTIONS] <COMMAND>

Commands:
  init                         Initialize a new block database
  import-gfile                 Import all blocks from the specified snapshot (`.g`) file into the block database, and optionally also verify the parent hashes
  import-era1                  Import all blocks from the specified directory (which is expected to contain `.era1` files) into the block database, and optionally also verify the parent hashes. The blocks are stored under the specified chain, which can be a name (e.g. `sonic`, `sepolia`) or a numeric ID
  import-era                   Import all blocks from the specified directory (which is expected to contain `.era` files) into the block database. The blocks are stored under the specified chain, which can be a name (e.g. `sonic`, `sepolia`) or a numeric ID
  import-erae                  Import all blocks from the specified directory (which is expected to contain `.ere` or `.erae` files) into the block database, and optionally also verify the parent hashes. The blocks are stored under the specified chain, which can be a name (e.g. `sonic`, `sepolia`) or a numeric ID
  import-rules-update-heights  Import rules update heights from a JSON file into the block database for the specified chain, which can be a name (e.g. `sonic`, `sepolia`) or a numeric ID
  import-corrections           Import corrections from a JSON file into the block database for the specified chain, which can be a name (e.g. `sonic`, `sepolia`) or a numeric ID
  import-failed-bundles        Import failed bundles from a JSON file into the block database for the specified chain, which can be a name (e.g. `sonic`, `sepolia`) or a numeric ID
  fetch                        Fetch blocks from a remote block service and store them in the local database
  fetch-metadata               Fetch metadata (rules update heights and corrections) from a remote block service and store them in the local database
  list                         List all block ranges for all chains or only for the specific chain if specified. If url is not set this lists the locally stored block ranges, otherwise the block ranges of the remote block service
  verify                       Check that all parent hashes match the hash of the parent block starting from the specified block number with the specified block hash. The chain can be a name (e.g. `sonic`, `sepolia`) or a numeric ID
  purge                        Delete all blocks of the specified chain, optionally restricted to the range from `from` to `to`. The chain can be a name (e.g. `sonic`, `sepolia`) or a numeric ID
  view                         Print the block as JSON. The chain can be a name (e.g. `sonic`, `sepolia`) or a numeric ID
  view-rules-update-heights    Print the rules update heights stored in the block database for the specified chain, which can be a name (e.g. `sonic`, `sepolia`) or a numeric ID
  view-corrections             Print the corrections stored in the block database for the specified chain, which can be a name (e.g. `sonic`, `sepolia`) or a numeric ID
  start                        Start the block server
  help                         Print this message or the help of the given subcommand(s)

Options:
      --dir <DIR>  The path to the blockservice directory [default: .]
  -h, --help       Print help
```

Subcommand usage (e.g. for `init`)
```sh
cargo run --release -- init --help
```

**Note: by default, all commands assume that the db directory (called `.blockdb`) is in the current directory, however you can specify a different path using `--dir <DIR>`.**

## Running

### Create a new block database

```sh
cargo run --release -- init
```

### Import a Sonic `.g` file

Download the latest genesis file.
```sh
wget --trust-server-names https://genesis.soniclabs.com/latest-sonic-archive.g
wget --trust-server-names https://genesis.soniclabs.com/latest-testnet-archive.g
```

Import the genesis file.
```sh
cargo run --release -- import-gfile </path/to/snapshot.g>
```

### Import Ethereum `.era1`, `.era` and `.ere`/`.erae` files

- `.era1` files store pre-merge Ethereum history
- `.era` files store post-merge Ethereum beacon chain history. They don't store transaction receipts and therefore don't support parent hash verification, because the computed parent hash will always be incorrect.
- `.ere` files (also published as `.erae`) store both pre- and post-merge Ethereum history. They are intended as a uniform storage for the full history, but are currently not as widely adopted.

*Note: For chains with both pre- and post-merge history, either import the `.ere`/`.erae` files, or first import the `.era1` files and then the `.era` files.*

Download all era1/era/ere/erae files.
```sh
# era1 files for sepolia
wget --recursive --no-parent https://sepolia.era1.nimbus.team
# era files for sepolia
wget --recursive --no-parent https://sepolia.era.nimbus.team
# erae files for sepolia
wget --input-file https://data.ethpandaops.io/erae/sepolia/urls.txt -P sepolia-erae/
# ere files for hoodi
wget --recursive --no-parent https://hoodi.ere.nimbus.team
```

Import era1/era/ere/erae files.
```sh
cargo run --release -- import-era1 </path/to/era1-directory> <chain-id-or-name> [--verify]
cargo run --release -- import-era </path/to/era-directory> <chain-id-or-name>
cargo run --release -- import-erae </path/to/erae-directory> <chain-id-or-name> [--verify]
```

### Import rules update heights

*Note: New rules update heights can be detected and applied automatically for Sonic chains. The import is not mandatory but can be used to verify that the detected rules update heights match the stored ones.*

```sh
cargo run --release -- import-rules-update-heights <chain-id-or-name> </path/to/rules-update-heights.json>
```

### Import corrections

*Note: Corrections are not needed for all chains.*

```sh
cargo run --release -- import-corrections <chain-id-or-name> </path/to/corrections.json>
```

### Import failed bundles

*Note: Only needed for Sonic blocks with failed bundles before Canto.*

```sh
cargo run --release -- import-failed-bundles <chain-id-or-name> </path/to/failed_bundles.json>
```

### Start the gRPC server (by default the port is 8080, configured in `blockservice.toml`)

```sh
cargo run --release -- start
```

### Fetch blocks from a gRPC server

```sh
cargo run --release -- fetch <url> <chain-id-or-name>
```
