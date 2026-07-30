use std::fs::File;
use std::io::{BufRead, BufReader};
use std::collections::HashMap;
use std::panic;

struct Program {
  registers: HashMap<String, String>,
  labels: HashMap<String, usize>,
  jump_stack: Vec<usize>,
  lines: Vec<String>,
  pointer: usize,
}

impl Program {
  fn new(lines: Vec<String>) -> Result<Self, Box<dyn std::error::Error>> {
    let mut labels = HashMap::new();
    // Collect labels
    for (index, line) in lines.iter().enumerate() {
      let trimmed = line.trim();
      
      // Skip empty lines and comments
      if trimmed.is_empty() || trimmed.starts_with('#') {
        continue; 
      }

      // A label is a line ending with ':' with no spaces before the colon
      // such as main:
      if trimmed.ends_with(":") {
        let label = trimmed.trim_end_matches(':').to_string();
        labels.insert(label, index);
      }
    }

    // find main branch  
    let pointer_result = panic::catch_unwind(|| {
      labels.get("main").copied().unwrap()
    });

    let pointer = match pointer_result {
      Ok(p) => p,
      Err(_) => {
        return Err(Box::from("No 'main' label found!"));
      }
    };

    Ok(Program {
      registers: HashMap::new(),
      labels,
      jump_stack: Vec::new(),
      lines,
      pointer,
    })
  }

  fn exec(&mut self) -> Result<(), Box<dyn std::error::Error>> {
    while self.pointer < self.lines.len() {
      let line = self.lines[self.pointer].trim().to_string();
      self.pointer += 1;

      if line.is_empty() || line.starts_with('#') || line.ends_with(":") {
        continue; // Skip empty lines and comments and labels
      }

      let instruction = line.split_whitespace().next().unwrap_or(""); 
      
      match instruction {
        "jmp" => {
          let label = line.split_whitespace().nth(1).unwrap_or("");

          if let Some(&target) = self.labels.get(label) {
            self.jump_stack.push(self.pointer); // Save the current pointer to the jump stack
            self.pointer = target; // Jump to the label
          } 
          else {
            return Err(Box::from(format!("Unknown label: {} - L#{}", label, self.pointer)));
          }
        }
        "ret" => {
          let return_value = line.split_whitespace().nth(1).unwrap_or("");
          self.registers.insert("z".to_string(), return_value.to_string());

          if let Some(return_pointer) = self.jump_stack.pop() {
            self.pointer = return_pointer; // Return to the last saved pointer
          } 
          else {
            return Err(Box::from(format!("Jump stack is empty, cannot return - L#{}", self.pointer)));
          }
        }
        "prt" => {
          // grab everything from within the quotes
          let args: Vec<&str> = vec![line.split('"').nth(1).unwrap_or("")];

          // find variables - {} - in the string and replace them with the value of the register
          let mut output = args[0].to_string();
          while let Some(start) = output.find('{') {
            if let Some(end) = output[start..].find('}') {
              let var_name = &output[start + 1..start + end];
              let var_value = self.registers.get(var_name).unwrap_or(&"".to_string()).to_string();
              output.replace_range(start..start + end + 1, &var_value);
            } 
            else {
              break; // No closing brace found
            }
          }

          println!("{}", output);
        }
        "reg" => {
          let args: Vec<&str> = vec![
            line.split_whitespace().nth(1).unwrap_or(""),
            line.split_whitespace().nth(2).unwrap_or("")
          ];

          // If the value is not set during the instruction, set it to 0
          let value = line.split_whitespace().nth(2).unwrap_or("0");

          if args[0].is_empty() {
            return Err(Box::from(format!("Register name is missing - L#{}", self.pointer)));
          }

          if args[0] == "z" {
            return Err(Box::from(format!("Cannot set register 'z' directly - L#{}", self.pointer)));
          }

          self.registers.insert(args[0].to_string(), value.to_string());
        }
        "sum" | "sub" | "mult" | "div" => {
          let args: Vec<&str> = vec![
            line.split_whitespace().nth(1).unwrap_or(""), 
            line.split_whitespace().nth(2).unwrap_or(""), 
            line.split_whitespace().nth(3).unwrap_or("")
          ];

          // validate that the registers exist, or that its an number if its not a register
          let mut lhs = 0;
          let mut rhs = 0 ;
          
          for (i, arg) in args.iter().enumerate() {
            match i {
              0 => {
                if let Some(value) = self.registers.get(*arg) {
                  lhs = value.parse::<i32>().unwrap_or(0);
                } 
                else {
                  lhs = arg.parse::<i32>().unwrap_or(0);
                }
              }
              1 => {
                if let Some(value) = self.registers.get(*arg) {
                  rhs = value.parse::<i32>().unwrap_or(0);
                } 
                else {
                  rhs = arg.parse::<i32>().unwrap_or(0);
                }
              }
              2 => {
                if let Some(_) = self.registers.get(*arg) {
                  match instruction {
                    "sum" => {
                      self.registers.insert(arg.to_string(), (lhs + rhs).to_string());
                    }
                    "sub" => {
                      self.registers.insert(arg.to_string(), (lhs - rhs).to_string());
                    }
                    "mult" => {
                      self.registers.insert(arg.to_string(), (lhs * rhs).to_string());
                    }
                    "div" => {
                      self.registers.insert(arg.to_string(), (lhs as f64 / rhs as f64).to_string());
                    }
                    _ => {}
                  }
                }
                else {
                  return Err(Box::from(format!("Unknown register for {}: {}", instruction, arg)));
                }
              }
              _ => {}
            }
          }
        }
        _ => {
          return Err(Box::from(format!("Unknown instruction: {} - L#{}", instruction, self.pointer)));
        }
      };
    }

    Ok(())
  }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
  let file = File::open("hello.gtr")?;
  let reader = BufReader::new(file);

  let mut program = Program::new(
    reader.lines().map(|line| line.unwrap()).collect()
  )?;

  // Execute program
  program.exec()
}