# Remap the checkout last so it also wins when it is inside HOME.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/build"$'\x1f'"--remap-path-prefix=$PWD=/src/tunnelmend/desktop"
