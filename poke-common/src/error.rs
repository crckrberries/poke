// TODO: same caveats as poke-common::config

use std::error::Error;

pub fn walk_err<F: Fn(&dyn Error, bool)>(err: &dyn Error, is_first: bool, fun: F) {
    fun(&err, is_first);

    let Some(source) = err.source() else {
        return;
    };

    walk_err(source, false, fun);
}
