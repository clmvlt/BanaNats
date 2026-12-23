#!/bin/sh
# Certificats de test, sans valeur : à relancer s'ils expirent.
set -e
cd "$(dirname "$0")"
subject() { echo "/O=BanaNats tests/CN=$1"; }
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 36500 \
  -keyout ca.key -out ca.pem -subj "$(subject "autorite de test")"
for role in server client; do
  openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
    -keyout $role.key -out $role.csr -subj "$(subject $role)"
  printf 'subjectAltName=IP:127.0.0.1,DNS:localhost\nbasicConstraints=critical,CA:FALSE\nextendedKeyUsage=%sAuth\n' $role > $role.ext
  openssl x509 -req -in $role.csr -CA ca.pem -CAkey ca.key -CAcreateserial \
    -days 36500 -extfile $role.ext -out $role.pem
done
rm -f ./*.csr ./*.ext ./*.srl ca.key
