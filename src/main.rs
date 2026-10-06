#![recursion_limit = "256"]

mod raytrace;

use bevy::{
    camera_controller::free_camera::{FreeCamera, FreeCameraPlugin},
    prelude::*,
};

use raytrace::{RaytraceCamera, RaytracePlugin};

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Voxel Raytracing".into(),
                    name: Some("voxel-raytracing".into()), // made a niri floating rule
                    ..default()
                }),
                ..default()
            }),
            FreeCameraPlugin,
            RaytracePlugin,
        ))
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn((
        RaytraceCamera,
        FreeCamera::default(),
        Transform::from_xyz(0.0, 2.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
