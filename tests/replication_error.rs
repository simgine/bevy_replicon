use bevy::{prelude::*, state::app::StatesPlugin};
use bevy_replicon::{
    prelude::*,
    server::server_tick::ServerTick,
    shared::{
        backend::channels::ServerChannel,
        replication::{
            deferred_entity::DeferredEntity,
            registry::{ctx::WriteCtx, receive_fns, rule_fns::RuleFns},
        },
    },
    test_app::ServerTestAppExt,
};
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use test_log::test;

#[test]
fn unreadable() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .finish();
    }

    server_app.connect_client(&mut client_app);

    let mut messages = client_app.world_mut().resource_mut::<ClientMessages>();
    messages.insert_received(ServerChannel::Updates, Vec::new());
    messages.insert_received(ServerChannel::Mutations, Vec::new());

    client_app.update();

    let mut errors = client_app
        .world_mut()
        .resource_mut::<Messages<ReplicationError>>();
    assert_eq!(
        errors.drain().collect::<Vec<_>>(),
        [
            ReplicationError::Update { tick: None },
            ReplicationError::Mutate { tick: None },
        ]
    );
}

#[test]
fn unappliable() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .replicate::<TestComponent>()
        .set_receive_fns::<TestComponent>(
            write_unless_invalid,
            receive_fns::default_remove::<TestComponent>,
        )
        .finish();
    }

    server_app.connect_client(&mut client_app);

    let server_entity = server_app
        .world_mut()
        .spawn((Replicated, TestComponent { invalid: false }))
        .id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    let mut errors = client_app
        .world_mut()
        .resource_mut::<Messages<ReplicationError>>();
    assert_eq!(errors.drain().count(), 0);

    server_app
        .world_mut()
        .get_mut::<TestComponent>(server_entity)
        .unwrap()
        .invalid = true;

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    let mutate_tick = **server_app.world().resource::<ServerTick>();
    let mut errors = client_app
        .world_mut()
        .resource_mut::<Messages<ReplicationError>>();
    assert_eq!(
        errors.drain().collect::<Vec<_>>(),
        [ReplicationError::Mutate {
            tick: Some(mutate_tick)
        }]
    );

    server_app
        .world_mut()
        .spawn((Replicated, TestComponent { invalid: true }));

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    let update_tick = **server_app.world().resource::<ServerTick>();
    let mut errors = client_app
        .world_mut()
        .resource_mut::<Messages<ReplicationError>>();
    assert_eq!(
        errors.drain().collect::<Vec<_>>(),
        [ReplicationError::Update {
            tick: Some(update_tick)
        }]
    );
}

/// Writes the component unless it's marked as invalid.
fn write_unless_invalid(
    ctx: &mut WriteCtx,
    rule_fns: &RuleFns<TestComponent>,
    entity: &mut DeferredEntity,
    message: &mut Bytes,
) -> Result<()> {
    let component = rule_fns.deserialize(ctx, message)?;
    if component.invalid {
        return Err("invalid component".into());
    }
    entity.insert(component);

    Ok(())
}

#[derive(Component, Deserialize, Serialize)]
struct TestComponent {
    invalid: bool,
}
