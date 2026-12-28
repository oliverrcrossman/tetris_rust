// tetris inside of the teminal for Rust. Using the Crossterm crate for terminal manipulation in lists, a 1 means theres a square here so render "[]" and if 
//its a 0 render a .   every peice was written on a 4x4 grid but then flattened for efficency. playfield in 8x20 stored in ONE flat array of 160 i8 integers
//imports of libs
use std::io::{self, Write};
use std::time::Duration;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen, Clear, ClearType},
    cursor,
};
//all peice shapes formatted in one line for efficieny 
const O_BLOCK: [i8; 16] = [0,0,0,0,0,0,0,0,0,1,1,0,0,1,1,0];
const I_BLOCK: [i8; 16] = [0,1,0,0,0,1,0,0,0,1,0,0,0,1,0,0];
const T_BLOCK: [i8; 16] = [0,0,0,0,0,1,1,1,0,0,1,0,0,0,0,0];
const S_BLOCK: [i8; 16] = [0,0,0,0,0,0,0,0,0,0,1,1,0,1,1,0];
const Z_BLOCK: [i8; 16] = [0,0,0,0,0,0,0,0,1,1,0,0,0,1,1,0];
const J_BLOCK: [i8; 16] = [0,0,0,0,0,0,1,0,0,0,1,0,0,1,1,0];
const L_BLOCK: [i8; 16] = [0,0,0,0,0,1,0,0,0,1,0,0,0,1,1,0];
fn main() {
    game_loop().unwrap(); //calls game_loop to start. will panic on terminal errors
}
//writes current falling block onto perm board state
fn lock_block(board: &mut [i8; 160], block: &[i8; 16], x: isize, y: isize) {
    for row in 0..4 {
        for col in 0..4 {
            //to skip the empty parts in the array
            if block[row * 4 + col] == 0 {
                continue;
            }
            //calculate absolute board coords
            let bx = x + col as isize;
            let by = y + row as isize;
            //only lock peices that are inside of the bounds of the board
            if bx >= 0 && bx < 8 && by >= 0 && by < 20 {
                board[by as usize * 8 + bx as usize] = 1;
            }
        }
    }
}
//checks if pieces are hitting walls, floor, or other pieces
fn collides(board: &[i8; 160], block: &[i8; 16], x: isize, y: isize) -> bool {
    for row in 0..4 {
        for col in 0..4 {
            //only care about the solid parts of peices 
            if block[row * 4 + col] == 0 {
                continue;
            }
            let bx = x + col as isize;
            let by = y + row as isize;
            //checj wall and floor bounds
            if bx < 0 || bx >= 8 || by >= 20 {
                return true;
            }
            //to allow blocks to be above the board whilst spawning
            if by < 0 {
                continue;
            }
            //check for overlap with already existing locked blocks
            if board[by as usize * 8 + bx as usize] != 0 {
                return true;
            }
        }
    }
    false //no colisions detected 
}
//clear lines by checking the lines if they are full, deleting them and dropping the rest of them 
fn clear_lines(board: &mut [i8; 160]) -> usize {
    let mut cleared = 0;
    let mut row = 19isize; //start at verty bottom row
    while row >= 0 {
        let start = row as usize * 8;
        //check if all 8 cells are full (all 1/not 0)
        let full = board[start..start + 8].iter().all(|&cell| cell != 0);
        if full {
            cleared += 1;
            //shift all rows above down by exactly 1
            for y in (1..=row as usize).rev() {
                for x in 0..8 {
                    board[y * 8 + x] = board[(y - 1) * 8 + x];
                }
            }
            //top row will always become epmty after shift
            board[..8].fill(0);

            //do not decrement row herebecause it just fell
        } else {
            row -= 1;//move to check the next row
        }
    }
    cleared
}
//rotares 4x4 matrix 90 degrees clockwise 
fn rotate_block(block: &[i8; 16]) -> [i8; 16] {
    let mut rotated = [0; 16];
    for row in 0..4 {
        for col in 0..4 {
            //matrix rotation math mapped to a flat 1D array
            rotated[col * 4 + (3 - row)] = block[row * 4 + col];
        }
    }
    rotated
}
//helper to handle sequencing of locking a piece and tallying the score up
fn place_block(board: &mut [i8; 160], block: &[i8; 16], x: isize, y: isize, score: &mut usize) {
    lock_block(board, block, x, y);
    let cleared = clear_lines(board);
    *score += cleared * 100;
}
fn game_loop() -> std::io::Result<()> {
    let mut board = [0i8; 160];
    let blocks: [&[i8; 16]; 7] = [
        &I_BLOCK, &O_BLOCK, &T_BLOCK, &S_BLOCK,
        &Z_BLOCK, &J_BLOCK, &L_BLOCK,
    ];
    let mut piece_index = 0;
    let mut score = 0usize;
    let mut block = *blocks[piece_index];
    let mut x: isize = 2; //spawn near middle of the grid
    let mut y: isize = 0; //spawn at the top of the grid
    let mut stdout = io::stdout();
    //prepare terminal for game rendering, no echoing keystrokes and hidden cursor 
    terminal::enable_raw_mode()?;
    execute!(stdout, EnterAlternateScreen, cursor::Hide)?;
    //wrap game loop in a closure. ensures if there is a error it will break the loop and we can still run the
    //terminal cleanup code before cloing the program
    let result = (|| -> std::io::Result<()> {
        let mut last_fall = std::time::Instant::now();
        let fall_interval = Duration::from_millis(500);//standard gravity 

        let mut last_soft_drop = std::time::Instant::now();
        let soft_drop_interval = Duration::from_millis(50);//fast gravity for when holding down arrow
        loop {
            //restet cursor to top left 
            execute!(stdout, cursor::MoveTo(0, 0), Clear(ClearType::All))?;
            //render board
            for row in 0..20 {
                for col in 0..8 {
                    //start with whatever is locked onto the board
                    let mut cell = board[row * 8 + col];
                    //check if current falling block is occupying a spefific cell
                    let bx = col as isize - x;
                    let by = row as isize - y;
                    if bx >= 0 && bx < 4 && by >= 0 && by < 4 {
                        if block[by as usize * 4 + bx as usize] == 1 {
                            cell = 1;//temporarily draw falling block here
                        }
                    }
                    //print cell graphic 
                    if cell == 0 {
                        print!(" . ");
                    } else {
                        print!("[] ");
                    }
                }
                print!("\r\n"); // \r\n is required in in raw mode to move cursor to a new line 
            }
            print!("Score: {score}\r\n");
            print!("Left or Right: Move ... Up: Rotate\r\n");
            print!("Down: Soft drop ... Q: Quit\r\n");
            io::stdout().flush()?;//forcequit terminal and draw what was just printed 

            //check for user input with a 10ms timeout
            if event::poll(Duration::from_millis(10))? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Char('q') => break, //quit game
                            KeyCode::Left => {
                                //only move if it wont hit a wall
                                if !collides(&board, &block, x - 1, y) {
                                    x -= 1;
                                }
                            }
                            KeyCode::Right => {
                                //only move if it wont hit a wall
                                if !collides(&board, &block, x + 1, y) {
                                    x += 1;
                                }
                            }
                            KeyCode::Down => {
                                if last_soft_drop.elapsed() >= soft_drop_interval {
                                    if !collides(&board, &block, x, y + 1) {
                                        y += 1;
                                    } else {
                                        //if cant go anylower, lockit and spawn the next peice same jobs as place_block and spawn below
                                        lock_block(&mut board, &block, x, y);
                                        score += clear_lines(&mut board) * 100;
                                        piece_index = (piece_index + 1) % blocks.len();
                                        block = *blocks[piece_index];
                                        x = 2;
                                        y = 0;
                                        last_fall = std::time::Instant::now();
                                        //no game over check here unlike gavity path below
                                    }

                                    last_soft_drop = std::time::Instant::now();
                                }
                            }
                            //rotate, build the roatted shape, only keep it if it fits where it currently is
                            KeyCode::Up => {
                                let rotated = rotate_block(&block);
                                if !collides(&board, &rotated, x, y) {
                                    block = rotated;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            //gravity
            if last_fall.elapsed() >= fall_interval {
                if !collides(&board, &block, x, y + 1) {
                    y += 1; // room bleow, fall one more row
                } else {
                    //landed: locks, clears lines, tallies score
                    place_block(&mut board, &block, x, y, &mut score);
                    //spawn next peice '% blocks.len()' wraps 6 to 0 so peices cycle I-O-T-S-Z-J-L-I-O... all in order
                    piece_index = (piece_index + 1) % blocks.len();
                    block = *blocks[piece_index];
                    x = 2;
                    y = 0;

                    //game over if the new peice overlaps with an existing one the second it spawns
                    if collides(&board, &block, x, y) {
                        break;
                    }
                }
                last_fall = std::time::Instant::now(); //reset gravity timer
            }
        }
        Ok(())
    })(); //the () is what acutally calls closure

    //terminal cleanup, will always run
    execute!(stdout, cursor::Show, LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;
    result //handback any error that happened inside the closure 
}