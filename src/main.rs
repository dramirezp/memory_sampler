// Copyright (c) 2025 David Ramirez Perez <dramirezp@gmail.com>
// Licensed under the MIT License. See LICENSE file in the project root for full license information.

use anyhow::{Context, Result};
use chrono::{DateTime, Local};
use clap::Parser;
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Arc;
use std::time::Duration;
use sysinfo::{System, ProcessesToUpdate};
use tokio::sync::Mutex;
use tokio::time;

/// Command-line arguments for the process monitor
#[derive(Parser, Debug)]
#[command(name = "process-monitor")]
#[command(about = "Monitor CPU and memory usage of Linux processes")]
struct Args {
    /// List of process names to monitor (comma separated)
    #[arg(short, long)]
    processes: String,

    /// Sampling interval in seconds
    #[arg(short = 'i', long, default_value = "5")]
    interval: u64,

    /// Maximum runtime in seconds (0 = infinite)
    #[arg(short = 't', long, default_value = "0")]
    max_time: u64,

    /// Output directory for log files
    #[arg(short, long, default_value = "./logs")]
    output_dir: String,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
}

/// Represents information about a process at a specific point in time
#[derive(Debug, Clone)]
struct ProcessInfo {
    pid: u32,
    name: String,
    cpu_usage: f32,
    memory_usage: u64,
    memory_percent: f32,
    timestamp: DateTime<Local>,
}

/// Main struct for monitoring processes
struct ProcessMonitor {
    system: System,
    process_names: Vec<String>,
    interval: Duration,
    output_dir: String,
    verbose: bool,
    file_handles: Arc<Mutex<HashMap<String, std::fs::File>>>,
}

impl ProcessMonitor {
    /// Creates a new ProcessMonitor from command-line arguments
    ///
    /// # Arguments
    ///
    /// * `args` - The command-line arguments
    ///
    /// # Returns
    ///
    /// A Result containing the new ProcessMonitor or an error
    fn new(args: Args) -> Result<Self> {
        let process_names: Vec<String> = args
            .processes
            .split(',')
            .map(|s| s.trim().to_string())
            .collect();

        // Create output directory if it doesn't exist
        std::fs::create_dir_all(&args.output_dir)
            .context("Failed to create output directory")?;

        Ok(ProcessMonitor {
            system: System::new_all(),
            process_names,
            interval: Duration::from_secs(args.interval),
            output_dir: args.output_dir,
            verbose: args.verbose,
            file_handles: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    /// Initializes log files for each monitored process
    ///
    /// Creates a log file for each process being monitored, adds a header if the file is new,
    /// and stores the file handles for later use.
    async fn initialize_log_files(&self) -> Result<()> {
        let mut handles = self.file_handles.lock().await;
        
        for process_name in &self.process_names {
            let filename = format!("{}/{}_monitor.txt", self.output_dir, process_name);
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&filename)
                .context(format!("Failed to create log file: {}", filename))?;

            // Write header if file is empty
            if file.metadata()?.len() == 0 {
                writeln!(
                    file,
                    "# Process Monitor Log for: {}\n# Format: TIMESTAMP | PID | CPU% | MEMORY_KB | MEMORY%",
                    process_name
                )?;
                writeln!(file, "# Started at: {}", Local::now().format("%Y-%m-%d %H:%M:%S"))?;
                writeln!(file, "---")?;
            }

            handles.insert(process_name.clone(), file);
        }

        Ok(())
    }

    /// Finds all processes with names containing the given string
    ///
    /// # Arguments
    ///
    /// * `name` - The process name to search for
    ///
    /// # Returns
    ///
    /// A vector of ProcessInfo structs for matching processes
    fn find_processes_by_name(&mut self, name: &str) -> Vec<ProcessInfo> {
        // In 0.36 the refresh_processes method changed to take an enum parameter
        self.system.refresh_processes(ProcessesToUpdate::All, false);
        let mut found_processes = Vec::new();

        for (pid, process) in self.system.processes() {
            let process_name = process.name().to_string_lossy();
            if process_name.contains(name) || process_name == name {
                let process_info = ProcessInfo {
                    pid: pid.as_u32(),
                    name: process_name.to_string(),
                    cpu_usage: process.cpu_usage(),
                    memory_usage: process.memory() / 1024, // Convert to KB
                    memory_percent: (process.memory() as f32 / self.system.total_memory() as f32) * 100.0,
                    timestamp: Local::now(),
                };
                found_processes.push(process_info);
            }
        }

        found_processes
    }

    /// Logs information about processes to their respective log files
    ///
    /// # Arguments
    ///
    /// * `target_name` - The name of the process type being monitored
    /// * `processes` - A slice of ProcessInfo structs to log
    ///
    /// # Returns
    ///
    /// A Result indicating success or failure
    async fn log_process_info(&self, target_name: &str, processes: &[ProcessInfo]) -> Result<()> {
        let mut handles = self.file_handles.lock().await;
        
        if let Some(file) = handles.get_mut(target_name) {
            for process in processes {
                let log_entry = format!(
                    "{} | {} | {:.2}% | {} KB | {:.2}%",
                    process.timestamp.format("%Y-%m-%d %H:%M:%S"),
                    process.pid,
                    process.cpu_usage,
                    process.memory_usage,
                    process.memory_percent
                );
                
                writeln!(file, "{}", log_entry)?;
                
                if self.verbose {
                    println!("[{}] {}: {}", target_name, process.name, log_entry);
                }
            }
            
            file.flush()?;
        }

        Ok(())
    }

    /// Performs a single monitoring cycle
    ///
    /// For each process name in the list, finds matching processes
    /// and logs their resource usage. If no matching processes are found,
    /// logs that the process was not found.
    async fn monitor_cycle(&mut self) -> Result<()> {
        for process_name in self.process_names.clone() {
            let processes = self.find_processes_by_name(&process_name);
            
            if processes.is_empty() {
                if self.verbose {
                    println!("⚠️  Process '{}' not found", process_name);
                }
                
                // Log that process was not found
                let mut handles = self.file_handles.lock().await;
                if let Some(file) = handles.get_mut(&process_name) {
                    writeln!(
                        file,
                        "{} | NOT_FOUND | 0.00% | 0 KB | 0.00%",
                        Local::now().format("%Y-%m-%d %H:%M:%S")
                    )?;
                    file.flush()?;
                }
            } else {
                self.log_process_info(&process_name, &processes).await?;
                
                if self.verbose {
                    println!("✅ Found {} instances of '{}'", processes.len(), process_name);
                }
            }
        }

        Ok(())
    }

    /// Main monitoring function
    ///
    /// Initializes log files and begins the monitoring loop, sampling at the specified interval
    /// until the maximum runtime is reached or the user interrupts with Ctrl+C.
    ///
    /// # Arguments
    ///
    /// * `max_time` - Maximum runtime in seconds (0 = run indefinitely)
    ///
    /// # Returns
    ///
    /// A Result indicating success or failure
    async fn run(&mut self, max_time: u64) -> Result<()> {
        println!("🚀 Starting Process Monitor");
        println!("📋 Monitoring processes: {:?}", self.process_names);
        println!("⏱️  Sampling interval: {:?}", self.interval);
        println!("📂 Output directory: {}", self.output_dir);
        
        if max_time > 0 {
            println!("⏰ Max runtime: {} seconds", max_time);
        } else {
            println!("♾️  Running indefinitely (Ctrl+C to stop)");
        }
        
        println!("---");

        self.initialize_log_files().await?;

        let start_time = std::time::Instant::now();
        let mut interval_timer = time::interval(self.interval);

        loop {
            // Check if max time has been reached
            if max_time > 0 && start_time.elapsed().as_secs() >= max_time {
                println!("⏰ Max runtime reached. Stopping monitor.");
                break;
            }

            // Wait for next interval
            interval_timer.tick().await;

            // Perform monitoring cycle
            if let Err(e) = self.monitor_cycle().await {
                eprintln!("❌ Error during monitoring cycle: {}", e);
                continue;
            }

            if self.verbose {
                println!("---");
            }
        }

        println!("✅ Process monitoring completed");
        Ok(())
    }
}

/// Main application entry point
///
/// Parses command-line arguments, sets up the process monitor,
/// and handles graceful shutdown on Ctrl+C.
#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    
    // Handle Ctrl+C gracefully
    let (tx, mut rx) = tokio::sync::mpsc::channel::<()>(1);
    
    tokio::spawn(async move {
        tokio::signal::ctrl_c().await.unwrap();
        println!("\n🛑 Received Ctrl+C, shutting down gracefully...");
        let _ = tx.send(()).await;
    });

    let mut monitor = ProcessMonitor::new(args)?;
    
    let monitor_task = tokio::spawn(async move {
        let max_time = if let Some(position) = std::env::args().collect::<Vec<_>>().get(1..).unwrap_or(&[]).iter()
            .position(|x| x == "--max-time" || x == "-t") {
            std::env::args().collect::<Vec<_>>().get(position + 1).unwrap_or(&"0".to_string()).parse::<u64>().unwrap_or(0)
        } else {
            0
        };
        
        monitor.run(max_time).await
    });

    tokio::select! {
        result = monitor_task => {
            match result {
                Ok(Ok(())) => println!("✅ Monitor completed successfully"),
                Ok(Err(e)) => eprintln!("❌ Monitor failed: {}", e),
                Err(e) => eprintln!("❌ Task failed: {}", e),
            }
        }
        _ = rx.recv() => {
            println!("🛑 Graceful shutdown completed");
        }
    }

    Ok(())
}

// Ejemplo de uso:
// cargo run -- --processes "firefox,code,rust" --interval 10 --max-time 300 --output-dir ./process_logs --verbose
// 
// Esto monitoreará:
// - firefox, code, y cualquier proceso con "rust" en el nombre
// - Cada 10 segundos
// - Por 5 minutos (300 segundos)
// - Guardando logs en ./process_logs/
// - Con output verbose

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_process_info_creation() {
        let process_info = ProcessInfo {
            pid: 1234,
            name: "test_process".to_string(),
            cpu_usage: 15.5,
            memory_usage: 1024,
            memory_percent: 2.3,
            timestamp: Local::now(),
        };

        assert_eq!(process_info.pid, 1234);
        assert_eq!(process_info.name, "test_process");
        assert_eq!(process_info.cpu_usage, 15.5);
    }

    #[tokio::test]
    async fn test_log_file_initialization() {
        let temp_dir = std::env::temp_dir();
        let test_dir = temp_dir.join("test_process_monitor");
        std::fs::create_dir_all(&test_dir).unwrap();

        let args = Args {
            processes: "test".to_string(),
            interval: 5,
            max_time: 0,
            output_dir: test_dir.to_string_lossy().to_string(),
            verbose: false,
        };

        let monitor = ProcessMonitor::new(args).unwrap();
        assert!(monitor.initialize_log_files().await.is_ok());

        // Cleanup
        std::fs::remove_dir_all(&test_dir).unwrap();
    }
}
