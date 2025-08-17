# Memory Sampler

A Rust-based utility for monitoring CPU and memory usage of processes on Linux and macOS systems.

## Overview

Memory Sampler is a command-line tool that allows you to monitor the CPU and memory usage of specific processes over time. It samples the resource usage at regular intervals and logs the data to files for later analysis.

## Features

- Monitor multiple processes simultaneously
- Configurable sampling interval
- Set maximum runtime or run indefinitely
- Detailed logs with timestamps
- Customizable output directory
- Graceful shutdown with Ctrl+C

## Usage

```bash
cargo run -- --processes "PROCESS_NAMES" [OPTIONS]
```

### Example

```bash
cargo run -- --processes "firefox,chrome,code" --interval 10 --max-time 300 --output-dir ./logs --verbose
```

This command will:
- Monitor processes with names containing "firefox", "chrome", or "code"
- Sample every 10 seconds
- Run for 5 minutes (300 seconds)
- Save logs to the "./logs" directory
- Display verbose output in the terminal

### Command Line Arguments

| Argument | Short | Description | Default |
|----------|-------|-------------|---------|
| `--processes` | `-p` | Comma-separated list of process names to monitor | (required) |
| `--interval` | `-i` | Sampling interval in seconds | 5 |
| `--max-time` | `-t` | Maximum runtime in seconds (0 = infinite) | 0 |
| `--output-dir` | `-o` | Directory for log files | "./logs" |
| `--verbose` | `-v` | Enable verbose output | false |

## Log Format

The program creates a separate log file for each monitored process, named `[process_name]_monitor.txt`. Each line in the log contains:

```
TIMESTAMP | PID | CPU% | MEMORY_KB | MEMORY%
```

Example:
```
2025-08-17 14:09:16 | 27985 | 0.12% | 18080 KB | 0.07%
```

## Implementation Details

The program uses the following Rust crates:
- `sysinfo`: For gathering system and process information
- `tokio`: For asynchronous operation
- `clap`: For command-line argument parsing
- `chrono`: For timestamp formatting
- `anyhow`: For error handling

The core functionality is implemented in the `ProcessMonitor` struct, which handles:
1. Finding processes by name
2. Sampling their resource usage
3. Logging the data to files
4. Managing the monitoring lifecycle

## Requirements

- Rust 1.75 or later
- Cargo package manager

## Building from Source

```bash
# Clone the repository
git clone <repository-url>
cd memory-sampler

# Build the project
cargo build --release

# Run the executable
./target/release/memory_sampler --processes "firefox" --verbose
```

## License

This project is licensed under the MIT License - see below for details:

```
MIT License

Copyright (c) 2025 David Ramirez Perez <dramirezp@gmail.com>

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
