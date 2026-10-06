use bevy::{
    core_pipeline::{
        Core3d, Core3dSystems, FullscreenShader,
        core_3d::{CORE_3D_DEPTH_FORMAT, main_opaque_pass_3d},
    },
    prelude::*,
    render::{
        GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        diagnostic::RecordDiagnostics,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        globals::{GlobalsBuffer, GlobalsUniform},
        render_resource::{binding_types::*, *},
        renderer::{RenderContext, RenderDevice, ViewQuery},
        texture::{CachedTexture, TextureCache},
        view::{
            ExtractedView, ViewDepthTexture, ViewTarget, ViewUniform, ViewUniformOffset,
            ViewUniforms,
        },
    },
};

const RAYTRACE_SHADER: &str = "shaders/raytrace.wgsl";
const PRESENT_SHADER: &str = "shaders/present.wgsl";

const WORKGROUP_SIZE: u32 = 8;
const COLOR_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
const DEPTH_FORMAT: TextureFormat = TextureFormat::R32Float;

pub struct RaytracePlugin;

impl Plugin for RaytracePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractComponentPlugin::<RaytraceCamera>::default());

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_gpu_resource::<SpecializedRenderPipelines<RaytracePipelines>>()
            .add_systems(RenderStartup, init_pipelines)
            .add_systems(
                Render,
                (
                    prepare_view_textures.in_set(RenderSystems::PrepareResources),
                    prepare_present_pipelines.in_set(RenderSystems::Prepare),
                    prepare_bind_groups.in_set(RenderSystems::PrepareBindGroups),
                ),
            )
            .add_systems(
                Core3d,
                raytrace_pass
                    .in_set(Core3dSystems::MainPass)
                    .before(main_opaque_pass_3d),
            );
    }
}

#[derive(Component, Clone, Copy, Default, ExtractComponent)]
#[require(Camera3d)]
#[extract_component_sync_target((Self, RaytraceViewTextures, PresentPipelineId, RaytraceBindGroups))]
pub struct RaytraceCamera;

#[derive(Component)]
pub struct RaytraceViewTextures {
    color: CachedTexture,
    depth: CachedTexture,
}

fn prepare_view_textures(
    mut commands: Commands,
    mut texture_cache: ResMut<TextureCache>,
    device: Res<RenderDevice>,
    views: Query<(Entity, &ExtractedCamera), With<RaytraceCamera>>,
) {
    for (entity, camera) in &views {
        let Some(size) = camera.physical_viewport_size else {
            commands.entity(entity).remove::<RaytraceViewTextures>();
            continue;
        };
        let mut texture = |label, format| {
            texture_cache.get(
                &device,
                TextureDescriptor {
                    label: Some(label),
                    size: Extent3d {
                        width: size.x,
                        height: size.y,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format,
                    usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
            )
        };
        let textures = RaytraceViewTextures {
            color: texture("raytrace_color", COLOR_FORMAT),
            depth: texture("raytrace_depth", DEPTH_FORMAT),
        };
        commands.entity(entity).insert(textures);
    }
}

#[derive(Resource)]
struct RaytracePipelines {
    raytrace_layout: BindGroupLayoutDescriptor,
    raytrace_pipeline: CachedComputePipelineId,
    present_layout: BindGroupLayoutDescriptor,
    present_shader: Handle<Shader>,
    fullscreen_vertex: VertexState,
}

fn init_pipelines(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    fullscreen_shader: Res<FullscreenShader>,
    pipeline_cache: Res<PipelineCache>,
) {
    let raytrace_layout = BindGroupLayoutDescriptor::new(
        "raytrace_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<GlobalsUniform>(false),
                texture_storage_2d(COLOR_FORMAT, StorageTextureAccess::WriteOnly),
                texture_storage_2d(DEPTH_FORMAT, StorageTextureAccess::WriteOnly),
            ),
        ),
    );
    let raytrace_pipeline = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("raytrace_pipeline".into()),
        layout: vec![raytrace_layout.clone()],
        shader: asset_server.load(RAYTRACE_SHADER),
        entry_point: Some("raytrace".into()),
        ..default()
    });

    let present_layout = BindGroupLayoutDescriptor::new(
        "present_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: false }),
                texture_2d(TextureSampleType::Float { filterable: false }),
            ),
        ),
    );

    commands.insert_resource(RaytracePipelines {
        raytrace_layout,
        raytrace_pipeline,
        present_layout,
        present_shader: asset_server.load(PRESENT_SHADER),
        fullscreen_vertex: fullscreen_shader.to_vertex_state(),
    });
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PresentPipelineKey {
    target_format: TextureFormat,
    samples: u32,
}

impl SpecializedRenderPipeline for RaytracePipelines {
    type Key = PresentPipelineKey;

    fn specialize(&self, key: Self::Key) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("present_pipeline".into()),
            layout: vec![self.present_layout.clone()],
            vertex: self.fullscreen_vertex.clone(),
            fragment: Some(FragmentState {
                shader: self.present_shader.clone(),
                targets: vec![Some(ColorTargetState {
                    format: key.target_format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            depth_stencil: Some(DepthStencilState {
                format: CORE_3D_DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::GreaterEqual),
                stencil: default(),
                bias: default(),
            }),
            multisample: MultisampleState {
                count: key.samples,
                ..default()
            },
            ..default()
        }
    }
}

#[derive(Component)]
pub struct PresentPipelineId(CachedRenderPipelineId);

fn prepare_present_pipelines(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    mut specialized: ResMut<SpecializedRenderPipelines<RaytracePipelines>>,
    pipelines: Res<RaytracePipelines>,
    views: Query<(Entity, &ExtractedView, &Msaa), With<RaytraceCamera>>,
) {
    for (entity, view, msaa) in &views {
        let key = PresentPipelineKey {
            target_format: view.target_format,
            samples: msaa.samples(),
        };
        let id = specialized.specialize(&pipeline_cache, &pipelines, key);
        commands.entity(entity).insert(PresentPipelineId(id));
    }
}

#[derive(Component)]
pub struct RaytraceBindGroups {
    raytrace: BindGroup,
    present: BindGroup,
}

fn prepare_bind_groups(
    mut commands: Commands,
    device: Res<RenderDevice>,
    pipelines: Res<RaytracePipelines>,
    pipeline_cache: Res<PipelineCache>,
    view_uniforms: Res<ViewUniforms>,
    globals: Res<GlobalsBuffer>,
    views: Query<(Entity, &RaytraceViewTextures)>,
) {
    let (Some(view_binding), Some(globals_binding)) =
        (view_uniforms.uniforms.binding(), globals.buffer.binding())
    else {
        return;
    };

    for (entity, textures) in &views {
        let raytrace = device.create_bind_group(
            "raytrace_bind_group",
            &pipeline_cache.get_bind_group_layout(&pipelines.raytrace_layout),
            &BindGroupEntries::sequential((
                view_binding.clone(),
                globals_binding.clone(),
                &textures.color.default_view,
                &textures.depth.default_view,
            )),
        );
        let present = device.create_bind_group(
            "present_bind_group",
            &pipeline_cache.get_bind_group_layout(&pipelines.present_layout),
            &BindGroupEntries::sequential((
                &textures.color.default_view,
                &textures.depth.default_view,
            )),
        );
        commands
            .entity(entity)
            .insert(RaytraceBindGroups { raytrace, present });
    }
}

fn raytrace_pass(
    view: ViewQuery<(
        &ExtractedCamera,
        &ViewTarget,
        &ViewDepthTexture,
        &ViewUniformOffset,
        &RaytraceViewTextures,
        &RaytraceBindGroups,
        &PresentPipelineId,
    )>,
    pipelines: Res<RaytracePipelines>,
    pipeline_cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (camera, target, depth, view_offset, textures, bind_groups, present_id) =
        view.into_inner();

    let (Some(raytrace_pipeline), Some(present_pipeline)) = (
        pipeline_cache.get_compute_pipeline(pipelines.raytrace_pipeline),
        pipeline_cache.get_render_pipeline(present_id.0),
    ) else {
        return;
    };

    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();

    {
        let size = textures.color.texture.size();
        let mut pass = ctx
            .command_encoder()
            .begin_compute_pass(&ComputePassDescriptor {
                label: Some("raytrace"),
                timestamp_writes: None,
            });
        let span = diagnostics.pass_span(&mut pass, "raytrace");
        pass.set_pipeline(raytrace_pipeline);
        pass.set_bind_group(0, &bind_groups.raytrace, &[view_offset.offset]);
        pass.dispatch_workgroups(
            size.width.div_ceil(WORKGROUP_SIZE),
            size.height.div_ceil(WORKGROUP_SIZE),
            1,
        );
        span.end(&mut pass);
    }

    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("present"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let span = diagnostics.pass_span(&mut pass, "present");
    if let Some(viewport) = camera.viewport.as_ref() {
        pass.set_camera_viewport(viewport);
    }
    pass.set_render_pipeline(present_pipeline);
    pass.set_bind_group(0, &bind_groups.present, &[]);
    pass.draw(0..3, 0..1);
    span.end(&mut pass);
}
