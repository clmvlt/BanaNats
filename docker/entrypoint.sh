#!/bin/sh


# Backwards compatibility for docker version that run BanaNats as root user
# Change ownership of /db if it exists
if [ ! -d "/db" ]; then
  mkdir -p /db
fi
chown -R bananats:bananats /db

ARGS="--host=0.0.0.0 --db-path=/db --proto-schemas-path=/protoschemas/default --cddl-schemas-path=/cddlschemas/default ${@}"

# Check if the current user UID is 1001 to support running as a different as non-root user
# also the entrypoint
if [ "$(id -u)" -eq 1001 ]; then
  # Start the process directly
  exec /cmd/bananats-web ${ARGS}
else
  # Switch to bananats user and execute with all arguments
  exec su -c "/cmd/bananats-web ${ARGS}" bananats
fi