#![feature(default_field_values)]

use std::time::{Duration, Instant};

use bloblib::prelude::*;
// use vexide::{color::Color, display::{Font, FontSize, Text}};

#[cfg(target_os = "vexos")]
use vex_sdk_jumptable as _;
use vexide::{color::Color, display::{Font, FontSize, Text}};

// #[cfg(not(target_os = "vexos"))]
// #[allow(unused_imports)]
// use vex_sdk_desktop::sdk as _;

struct Robot {
    chassis: Chassis,
    lift_left: Motor,
    lift_right: Motor,
    claw: AdiDigitalOut,
    claw_dist: DistanceSensor,
    claw_open: bool,
    auto_claw: bool,
    display: Display
}

impl Compete for Robot {
    async fn autonomous(&mut self) {
        println!("Autonomous!");
        let mut timer = Instant::now();
        self.chassis.move_to_pose(12.0, 12.0, 0.0, 5000.0, MoveToPoseParams { local: true, .. }).await;
        self.chassis.move_to_pose(0.0, 0.0, 0.0, 5000.0, MoveToPoseParams { local: true, forwards: false, .. }).await;
        self.chassis.wait_until_done().await;
        println!("Move to Pose roundtrip completed in {}s", timer.elapsed().as_secs_f64());

        sleep(Duration::from_secs(3)).await;

        timer = Instant::now();
        self.chassis.move_to_point(12.0, 0.0, 5000.0, MoveToPointParams { local: true, .. }).await;
        self.chassis.move_to_point(0.0, 0.0, 5000.0, MoveToPointParams { local: true, forwards: false, .. }).await;
        self.chassis.wait_until_done().await;
        println!("Move to Point roundtrip completed in {}s", timer.elapsed().as_secs_f64());

        sleep(Duration::from_secs(3)).await;

        timer = Instant::now();
        self.chassis.turn_to_heading(90.0, 5000.0, TurnToHeadingParams { .. }).await;
        self.chassis.turn_to_heading(0.0, 5000.0, TurnToHeadingParams { .. }).await;
        self.chassis.wait_until_done().await;
        println!("Turn to Heading roundtrip completed in {}s", timer.elapsed().as_secs_f64());

        sleep(Duration::from_secs(3)).await;

        timer = Instant::now();
        self.chassis.turn_to_point(0.0, 10.0, 5000.0, TurnToPointParams { .. }).await;
        self.chassis.turn_to_point(0.0, 0.0, 5000.0, TurnToPointParams { .. }).await;
        self.chassis.wait_until_done().await;
        println!("Turn to Point roundtrip completed in {}s", timer.elapsed().as_secs_f64());
    }

    async fn driver(&mut self) {
        println!("Driver!");
        self.display.set_render_mode(vexide::display::RenderMode::DoubleBuffered);
        loop {
            let controller_state = self.chassis.controller.write().await.state();
            if let Ok(state) = controller_state {
                let left_y = state.left_stick.y();
                let right_x = state.right_stick.x();
                self.chassis.arcade(left_y, right_x, false, 0.5).await;
                self.display.erase(Color::BLACK);
                self.display.draw_text(
                    &Text::from_string(format!("{left_y}, {right_x}"),
                    Font::new(FontSize::SMALL, vexide::display::FontFamily::Proportional),
                    [10, 10]), Color::WHITE, Some(Color::BLACK));
                self.display.render();

                if state.button_l1.is_pressed() {
                    let _ = self.lift_left.set_voltage(12.0);
                    let _ = self.lift_right.set_voltage(12.0);
                } else if state.button_l2.is_pressed() {
                    let _ = self.lift_left.set_voltage(-12.0);
                    let _ = self.lift_right.set_voltage(-12.0);
                } else {
                    let _ = self.lift_left.set_voltage(0.0);
                    let _ = self.lift_right.set_voltage(0.0);
                }

                if state.button_r1.is_now_pressed() {
                    let _ = self.claw.set_low();
                    self.claw_open = true;
                } else if state.button_r2.is_now_pressed() {
                   let _ = self.claw.set_high();
                }

                if state.button_b.is_now_pressed() {
                    self.auto_claw = !self.auto_claw;
                }

                if let Ok(obj_option) = self.claw_dist.object() && self.auto_claw {
                    if let Some(obj) = &obj_option && !self.claw_open && obj.distance < 30 {
                        let _ = self.claw.set_high();
                    } else if let Some(obj) = &obj_option && self.claw_open && obj.distance > 130 {
                        self.claw_open = false;
                    } else if self.claw_open {
                        self.claw_open = false;
                    } else {
                        let _ = self.claw.set_low();
                    }
                }
            } else {
                sleep(Duration::from_millis(25)).await;
                continue;
            }
        }
    }

    async fn disabled(&mut self) {
        self.chassis.cancel_all_motions().await;
    }
}

#[vexide::main]
async fn main(peripherals: Peripherals) {
    // #[cfg(not(target_os = "vexos"))]
    // {
    //     use tracing::level_filters::LevelFilter;
    // 
    //     tracing_subscriber::fmt()
    //         .with_max_level(LevelFilter::DEBUG)
    //         .init();
    //     vex_sdk_desktop::init().expect("Simulator didn't initialize");
    // }

    // Drivetrain struct
    let drive = Drivetrain::new(
        // Left Side Motors
        vec![
            Motor::new(peripherals.port_1, Gearset::Blue, Direction::Reverse),
            Motor::new(peripherals.port_2, Gearset::Blue, Direction::Reverse),
        ],
        // Right Side Motors
        vec![
            Motor::new(peripherals.port_3, Gearset::Blue, Direction::Forward),
            Motor::new(peripherals.port_4, Gearset::Blue, Direction::Forward),
        ],
        10.625, // Track Width
        3.25, // Wheel Size
        36.0/60.0, // Gear Ratio (600 -> 360)
        8.0 // Horizontal Drift, 8.0 for tractions, 2.0 for omnis
    );
    
    // Odom Sensors, no tracking wheels yet :(
    let sensors = Sensors {
        imu: Some(InertialSensor::new(peripherals.port_9)), // Inertial Sensor
        ..Default::default()
    };

    // Main Chassis object, start it off with drivetrain, sensors and controller from earlier
    let mut chassis = Chassis::new(drive, sensors, peripherals.primary_controller);
    
    // Set linear PID
    chassis.linear = PidBuilder { kp: 10.0, kd: 3.0, .. }.into();
    // Set angular PID constants
    chassis.angular = PidBuilder { kp: 2.0, kd: 10.0, .. }.into();

    let lift_left = Motor::new(peripherals.port_20, Gearset::Red, Direction::Reverse);
    let lift_right = Motor::new(peripherals.port_10, Gearset::Red, Direction::Forward);
    let claw = AdiDigitalOut::new(peripherals.adi_h);
    let claw_dist = DistanceSensor::new(peripherals.port_19);

    let mut robot = Robot { chassis, lift_left, lift_right, claw, claw_dist, claw_open: true, auto_claw: true, display: peripherals.display };

    // Calibrate the drive and spawn the odom loop, then start the competition loop
    let _odom_loop = robot.chassis.calibrate(true).await;
    robot.compete().await;
}
