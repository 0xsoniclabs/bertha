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

use std::{
    ffi::OsStr,
    fs::{self, File},
    path::{Path, PathBuf},
};

use bertha_types::Block;
use reth_era::{common::file_ops::StreamReader, ere::file::EreReader};

use crate::Error;

mod common;
mod erae;

/// An accessor to parsed blocks from a directory containing `.ere` or `.erae` files.
pub struct EraDir {
    files: Vec<PathBuf>,
}

impl EraDir {
    /// Opens the directory at the given path and scans for `.ere` and `.erae` files.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let _span = tracy_client::span!("EraDir::open");
        let mut files = Vec::new();

        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                let path = entry.path();
                let extension = path.extension().and_then(OsStr::to_str);
                if matches!(extension, Some("ere" | "erae")) {
                    files.push(path);
                }
            }
        }

        if files.is_empty() {
            return Err(Error::Era(
                "directory does not contain any ere or erae files".to_string(),
            ));
        }

        Ok(Self { files })
    }

    /// Returns and iterator over blocks in descending order (w.r.t. block number). Because the
    /// files are parsed lazily while consuming the iterator, the yielded items are of type
    /// `Result<Block, Error>` to be able to propagate errors during parsing. Once an error was
    /// returned, the iterator will not yield any more blocks.
    pub fn blocks(mut self) -> impl Iterator<Item = Result<Block, Error>> {
        let _span = tracy_client::span!("EraDir::blocks");
        // File naming convention: <config-name>-<era-number>-<short-block-hash>.ere
        //     - config-name is the name of the network (mainnet, sepolia, hoodi, etc)
        //     - era-number is the number of the era stored in the file - for example, the genesis
        //       era file has number 0 - as a 5-digit 0-filled decimal integer
        //     - short-block-hash is the first 4 bytes of the hash of the last block in the file,
        //       lower-case hex-encoded (8 characters)
        // The files in the directory are expected to be for the same configuration, so sorting by
        // the file name in reverse order, sorts the files according to their era number.
        self.files.sort_by(|a, b| b.cmp(a)); // sort in reverse

        self.files.into_iter().flat_map(|path| {
            let _file_span = tracy_client::span!("process_file");
            match read_file(path) {
                Ok(blocks) => {
                    let mut blocks: Vec<_> = blocks.collect();
                    // The blocks in the files are in ascending order, so reverse them to get
                    // descending order.
                    blocks.reverse();
                    blocks
                }
                Err(err) => vec![Err(err)],
            }
        })
    }
}

/// Reads and parses a single `.ere` or `.erae` file at the given path, returning an iterator over
/// its blocks.
fn read_file(path: impl AsRef<Path>) -> Result<impl Iterator<Item = Result<Block, Error>>, Error> {
    let file = File::open(path.as_ref())?;
    let reader = EreReader::new(file);
    Ok(reader.iter().map(|result| {
        result
            .map_err(Error::E2S)
            .and_then(|block| erae::convert_block(&block))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[rstest::rstest]
    #[case::ere("ere")]
    #[case::erae("erae")]
    fn open_finds_ere_files_with_either_extension(#[case] extension: &str) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir
            .path()
            .join("hoodi-00000-6fac6299")
            .with_extension(extension);
        File::create(&file).unwrap();

        let era_dir = EraDir::open(dir.path()).unwrap();
        assert_eq!(era_dir.files, [file]);
    }

    #[test]
    fn open_fails_for_directory_without_matching_files() {
        let dir = tempfile::tempdir().unwrap();

        let result = EraDir::open(dir.path());
        assert!(
            matches!(result, Err(Error::Era(msg)) if msg == "directory does not contain any ere or erae files")
        );
    }
}
