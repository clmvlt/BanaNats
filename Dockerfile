## be build
FROM golang:1.27 AS build_be
ARG VERSION
WORKDIR /src
COPY . .
RUN  go build -ldflags "-X main.Version=$VERSION" -o /cmd/bananats-web ./cmd/server/main.go

## frontend build
FROM --platform=$BUILDPLATFORM node:22 AS build_fe
WORKDIR /frontend
COPY ./frontend .
RUN npm ci
RUN npm run build

### production image
FROM alpine:3
WORKDIR /
# Install deps
RUN apk add libc6-compat

# Create regular BanaNats user account
RUN addgroup -g 1001 bananats && \
    adduser -u 1001 -D bananats -G bananats -s /bin/sh

# Copy the needed binary from the builder stage
COPY --from=build_be /cmd/bananats-web /cmd/bananats-web
COPY --from=build_fe /frontend/dist /frontend/dist
RUN chown -R bananats:bananats /cmd/bananats-web /frontend

COPY docker/entrypoint.sh /entrypoint.sh
RUN chmod +x /entrypoint.sh

EXPOSE 31412/tcp
ENTRYPOINT ["/entrypoint.sh"]
