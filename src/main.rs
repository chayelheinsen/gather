use std::fs::File;
use std::io::{BufRead, BufReader};
use std::collections::HashMap;
use std::panic;
use regex::Regex;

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

  async fn exec(&mut self) -> Result<(), Box<dyn std::error::Error>> {
    while self.pointer < self.lines.len() {
      let line = self.lines[self.pointer].trim().to_string();
      self.pointer += 1;

      // Skip empty lines and comments and labels
      if line.is_empty() || line.starts_with('#') || line.ends_with(":") {
        continue;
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
          let re = Regex::new(r#""((?:[^"\\]|\\.)*)""#).unwrap();
          if let Some(caps) = re.captures(&line) {
            let content = caps.get(1).unwrap().as_str(); // includes \" inside

            // UNESCAPE the \" into real " for output:
            let unescaped = content.replace("\\\"", "\"");

            // find variables - {} - in the string and replace them with the value of the register
            let mut output = unescaped;
            while let Some(start) = output.find('{') {
              if let Some(end) = output[start..].find('}') {
                let var_name = &output[start + 1..start + end];
                let var_value = self.registers
                  .get(var_name)
                  .unwrap_or(&"".to_string())
                  .trim_matches('"')
                  .to_string();
                output.replace_range(start..start + end + 1, &var_value);
              }
              else {
                break; // No closing brace found
              }
            }
            println!("{}", output);
          }
          else {
            return Err(Box::from(format!("Print statement is missing a string - L#{}", self.pointer)));
          }
        }
        "reg" => {
          let args: Vec<&str> = vec![
            line.split_whitespace().nth(1).unwrap_or(""),
            line.split_whitespace().nth(2).unwrap_or("")
          ];

          // If the value is not set during the instruction, set it to 0
          let value = line.split_whitespace().nth(2).unwrap_or("0");
          // If the value is in quotes, remove the quotes
          // value = value.split('"').nth(1).unwrap_or(value);

          if args[0].is_empty() {
            return Err(Box::from(format!("Register name is missing - L#{}", self.pointer)));
          }

          if args[0] == "z" {
            return Err(Box::from(format!("Cannot set register 'z' directly - L#{}", self.pointer)));
          }

          // mov a b - copies the value of register a into register b
          self.registers.insert(args[0].to_string(), value.to_string());
        }
        "sum" | "sub" | "mult" | "div" => {
          let args: Vec<&str> = vec![
            line.split_whitespace().nth(1).unwrap_or(""),
            line.split_whitespace().nth(2).unwrap_or(""),
            line.split_whitespace().nth(3).unwrap_or("")
          ];

          // validate that the registers exist, or that it's a number if it's not a register
          let mut lhs = 0;
          let mut rhs = 0;
          
          let output_register = args[2];
          if output_register.is_empty() {
            return Err(Box::from(format!("Output register is missing - L#{}", self.pointer)));
          }

          if !self.registers.contains_key(args[2]) {
            return Err(Box::from(format!("Output register does not exist: {} - L#{}", args[2], self.pointer)));
          }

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
        "mov" => {
          let args: Vec<&str> = vec![
            line.split_whitespace().nth(1).unwrap_or(""),
            line.split_whitespace().nth(2).unwrap_or("")
          ];

          if args[0].is_empty() || args[1].is_empty() {
            return Err(Box::from(format!("Move instruction requires two arguments - L#{}", self.pointer)));
          }

          if args[1] == "z" {
            return Err(Box::from(format!("Cannot move to register 'z' directly - L#{}", self.pointer)));
          }

          if !self.registers.contains_key(args[1]) {
            return Err(Box::from(format!("Unknown register: {} - L#{}", args[1], self.pointer)));
          }

          let value = if let Some(value) = self.registers.get(args[0]) {
            value.clone()
          } 
          else {
            args[0].to_string()
          };

          // copy value from first arg to second arg register
          self.registers.insert(args[1].to_string(), value);
        }
        "slp" => {
          let milliseconds = line.split_whitespace().nth(1).unwrap_or("0").parse::<u64>().unwrap_or(0);
          tokio::time::sleep(std::time::Duration::from_millis(milliseconds)).await
        }
        "cmp" => {
          let args = vec![
            line.split_whitespace().nth(1).unwrap_or(""),
            line.split_whitespace().nth(2).unwrap_or(""),
            line.split_whitespace().nth(3).unwrap_or("")
          ];

          if args[0].is_empty() || args[1].is_empty() || args[2].is_empty() {
            return Err(Box::from(format!("Comparison requires three arguments - L#{}", self.pointer)));
          }

          let lhs = if let Some(value) = self.registers.get(args[0]) {
            value
          } 
          else {
            args[0]
          };

          let operator = args[1];
          match operator {
            "==" | "!=" | "<" | ">" | "<=" | ">=" => {},
            _ => {
              return Err(Box::from(format!("Unknown comparison operator: {} - L#{}", operator, self.pointer)));
            }
          }

          let rhs = if let Some(value) = self.registers.get(args[2]) {
            value
          } 
          else {
            args[2]
          };

          let comparison_result = match operator {
            "==" => lhs == rhs,
            "!=" => lhs != rhs,
            "<" => lhs < rhs,
            ">" => lhs > rhs,
            "<=" => lhs <= rhs,
            ">=" => lhs >= rhs,
            _ => false, // This case is already handled above
          };

          if !comparison_result {
            // find the else block and move the pointer to it
            let mut else_pointer = self.pointer;
            while else_pointer < self.lines.len() {
              let else_line = self.lines[else_pointer].trim();
              
              if else_line.starts_with("else") {
                self.pointer = else_pointer + 1; // Move pointer to the line after 'else'
                break;
              }

              else_pointer += 1;
            }
            
            // If no else block is found, return an error
            if else_pointer >= self.lines.len() {
              return Err(Box::from(format!("No else block found for comparison - L#{}", self.pointer)));
            }
          }
        }
        "else" => {
          // Skip the else block if the comparison was true
          let mut end_pointer = self.pointer;
          while end_pointer < self.lines.len() {
            let end_line = self.lines[end_pointer].trim();
            
            if end_line.starts_with("end") {
              self.pointer = end_pointer + 1; // Move pointer to the line after 'end'
              break;
            }

            end_pointer += 1;
          }
          
          // If no end block is found, return an error
          if end_pointer >= self.lines.len() {
            return Err(Box::from(format!("No end block found for else - L#{}", self.pointer)));
          }
        }
        "end" => {
          // Do nothing, just continue execution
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
  program.exec().await
}