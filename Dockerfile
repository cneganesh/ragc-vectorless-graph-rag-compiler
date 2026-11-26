# Use official Rust image
FROM rust:1.83-slim as builder

# Install system dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Set working directory
WORKDIR /app

# Copy Cargo files first (for caching)
COPY Cargo.toml .
COPY Cargo.lock* ./

# Create source directory structure
RUN mkdir -p src tests fixtures/docs

# Build core dependencies
COPY src/lib.rs Cargo.toml ./
RUN mkdir -p src && echo "pub fn main() {}" > src/main.rs

# Copy all source code
COPY src/ ./src/
COPY tests/ ./tests/
COPY fixtures/ ./fixtures/ 2>/dev/null || true
COPY docs/ ./docs/ 2>/dev/null || true
COPY .superpowers/ .superpowers/ 2>/dev/null || true

# Build the project
RUN cargo build --release

# Runtime stage
FROM rust:1.83-slim

WORKDIR /app

# Copy binaries from builder
COPY --from=builder /app/target/release/ragc /usr/local/bin/ragc

# Copy fixtures for testing
COPY tests/fixtures/ /app/tests/fixtures/
COPY docs/ /app/docs/ 2>/dev/null || true

# Default command
CMD ["ragc", "--help"]