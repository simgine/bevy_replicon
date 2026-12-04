use bevy::{ecs::entity_disabling::Disabled, prelude::*, state::app::StatesPlugin};
use bevy_replicon::{
    prelude::*,
    shared::server_entity_map::ServerEntityMap,
    test_app::{ServerTestAppExt, TestClientEntity},
};
use serde::{Deserialize, Serialize};
use test_log::test;

#[test]
fn single() {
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

    let server_entity = server_app.world_mut().spawn(Replicated).id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    let client_entity = *client_app
        .world()
        .resource::<ServerEntityMap>()
        .to_client()
        .get(&server_entity)
        .unwrap();

    server_app.world_mut().despawn(server_entity);

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(client_app.world().get_entity(client_entity).is_err());

    let entity_map = client_app.world().resource::<ServerEntityMap>();
    assert!(entity_map.to_client().is_empty());
    assert!(entity_map.to_server().is_empty());
}

#[test]
fn resource() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .replicate_resource::<TestResource>()
        .finish();
    }

    server_app.connect_client(&mut client_app);

    server_app.world_mut().insert_resource(TestResource);

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    assert!(client_app.world().contains_resource::<TestResource>());

    server_app.world_mut().remove_resource::<TestResource>();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(!client_app.world().contains_resource::<TestResource>());
}

#[test]
fn with_relations() {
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

    let server_entity = server_app
        .world_mut()
        .spawn((Replicated, children![Replicated]))
        .id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    let mut remote = client_app.world_mut().query::<&Remote>();
    assert_eq!(remote.iter(client_app.world()).len(), 2);

    server_app.world_mut().despawn(server_entity);

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert_eq!(remote.iter(client_app.world()).len(), 0);
}

#[test]
fn after_pause() {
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

    let server_entity = server_app.world_mut().spawn(Replicated).id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    let client_entity = *client_app
        .world()
        .resource::<ServerEntityMap>()
        .to_client()
        .get(&server_entity)
        .unwrap();

    let mut server_entity = server_app.world_mut().entity_mut(server_entity);
    server_entity.remove::<Replicated>();
    server_entity.despawn();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(
        client_app.world().get_entity(client_entity).is_ok(),
        "client shouldn't receive a despawn after replication pause"
    );

    let entity_map = client_app.world().resource::<ServerEntityMap>();
    assert!(!entity_map.to_client().is_empty());
    assert!(!entity_map.to_server().is_empty());

    client_app.world_mut().despawn(client_entity);

    let entity_map = client_app.world().resource::<ServerEntityMap>();
    assert!(entity_map.to_client().is_empty());
    assert!(entity_map.to_server().is_empty());
}

#[test]
fn after_pause_with_hierarchy() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .replicate::<ChildOf>()
        .finish();
    }

    server_app.connect_client(&mut client_app);

    let server_parent = server_app.world_mut().spawn(Replicated).id();
    let server_child = server_app
        .world_mut()
        .spawn((Replicated, ChildOf(server_parent)))
        .id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    let client_child = *client_app
        .world()
        .resource::<ServerEntityMap>()
        .to_client()
        .get(&server_child)
        .unwrap();

    // Pause replication for child.
    server_app
        .world_mut()
        .entity_mut(server_child)
        .remove::<Replicated>();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    assert!(client_app.world().get_entity(client_child).is_ok());
    let entity_map = client_app.world().resource::<ServerEntityMap>();
    assert_eq!(
        entity_map.to_client().get(&server_child),
        Some(&client_child)
    );
    assert_eq!(
        entity_map.to_server().get(&client_child),
        Some(&server_child)
    );

    server_app.world_mut().despawn(server_parent);
    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(client_app.world().get_entity(client_child).is_err());

    let entity_map = client_app.world().resource::<ServerEntityMap>();
    assert!(!entity_map.to_client().contains_key(&server_child));
    assert!(
        !entity_map.to_server().contains_key(&client_child),
        "mapping should be removed even if the entity was paused"
    );
}

#[test]
fn reenabled_client() {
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

    let server_entity = server_app.world_mut().spawn(Replicated).id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    let client_entity = *client_app
        .world()
        .resource::<ServerEntityMap>()
        .to_client()
        .get(&server_entity)
        .unwrap();

    let client = **client_app.world().resource::<TestClientEntity>();
    server_app.world_mut().entity_mut(client).insert(Disabled);
    server_app.world_mut().despawn(server_entity);

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(
        client_app.world().get_entity(client_entity).is_ok(),
        "disabled clients should not receive despawns"
    );

    server_app
        .world_mut()
        .entity_mut(client)
        .remove::<Disabled>();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(client_app.world().get_entity(client_entity).is_err());

    let entity_map = client_app.world().resource::<ServerEntityMap>();
    assert!(entity_map.to_client().is_empty());
    assert!(entity_map.to_server().is_empty());
}

#[test]
fn reenabled_client_with_pending_visibility_loss() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .add_visibility_filter::<EntityVisibility>()
        .finish();
    }

    server_app.connect_client(&mut client_app);

    let client = **client_app.world().resource::<TestClientEntity>();
    server_app
        .world_mut()
        .entity_mut(client)
        .insert(EntityVisibility);
    let server_entity = server_app
        .world_mut()
        .spawn((Replicated, EntityVisibility))
        .id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    let client_entity = *client_app
        .world()
        .resource::<ServerEntityMap>()
        .to_client()
        .get(&server_entity)
        .unwrap();

    // Record the visibility loss before disabling the client so its despawn is pending.
    server_app
        .world_mut()
        .entity_mut(client)
        .remove::<EntityVisibility>()
        .insert(Disabled);

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(
        client_app.world().get_entity(client_entity).is_ok(),
        "disabled clients should not receive visibility-loss despawns"
    );

    server_app.world_mut().despawn(server_entity);

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(
        client_app.world().get_entity(client_entity).is_ok(),
        "disabled clients should not receive despawns"
    );

    server_app
        .world_mut()
        .entity_mut(client)
        .remove::<Disabled>();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(client_app.world().get_entity(client_entity).is_err());

    let entity_map = client_app.world().resource::<ServerEntityMap>();
    assert!(entity_map.to_client().is_empty());
    assert!(entity_map.to_server().is_empty());
}

#[test]
fn signature() {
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

    let server_entity = server_app
        .world_mut()
        .spawn((Replicated, Signature::from(0)))
        .id();
    let client_entity = client_app.world_mut().spawn(Signature::from(0)).id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    server_app.world_mut().despawn(server_entity);

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(client_app.world().get_entity(client_entity).is_err());
}

#[test]
fn signature_replacement() {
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

    let client_entity = client_app.world_mut().spawn(Signature::from(0)).id();
    let old_server_entity = server_app
        .world_mut()
        .spawn((Replicated, Signature::from(0)))
        .id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    server_app.world_mut().despawn(old_server_entity);
    let new_server_entity = server_app
        .world_mut()
        .spawn((Replicated, Signature::from(0)))
        .id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(client_app.world().get::<Remote>(client_entity).is_some());

    let entity_map = client_app.world().resource::<ServerEntityMap>();
    assert!(!entity_map.to_client().contains_key(&old_server_entity));
    assert_eq!(
        entity_map.to_server().get(&client_entity),
        Some(&new_server_entity)
    );
}

#[test]
fn signature_with_hierarchy() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .replicate::<TestComponent>()
        .finish();
    }

    server_app.connect_client(&mut client_app);

    let client_parent = client_app.world_mut().spawn(Signature::from(0)).id();
    let client_child = client_app
        .world_mut()
        .spawn((Signature::from(1), ChildOf(client_parent)))
        .id();

    let server_parent = server_app
        .world_mut()
        .spawn((Replicated, Signature::from(0)))
        .id();
    server_app
        .world_mut()
        .spawn((Replicated, Signature::from(1), ChildOf(server_parent)));

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    assert!(client_app.world().get_entity(client_parent).is_ok());
    assert!(client_app.world().get_entity(client_child).is_ok());

    server_app.world_mut().despawn(server_parent);

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(client_app.world().get_entity(client_parent).is_err());
    assert!(client_app.world().get_entity(client_child).is_err());

    let server_parent = server_app
        .world_mut()
        .spawn((Replicated, Signature::from(0)))
        .id();
    server_app
        .world_mut()
        .spawn((Replicated, Signature::from(1), ChildOf(server_parent)));

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    let mut remote = client_app.world_mut().query::<&Remote>();
    assert_eq!(
        remote.iter(client_app.world()).len(),
        2,
        "entities should be replicated as new due to removal from the signature map"
    );
}

#[test]
fn hidden_entity() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .add_visibility_filter::<EntityVisibility>()
        .add_visibility_filter::<EntityVisibilityAfterFirst>()
        .add_visibility_filter::<EntityVisibilityAlwaysPresent>()
        .finish();
    }

    server_app.connect_client(&mut client_app);

    let server_entity1 = server_app
        .world_mut()
        .spawn((Replicated, EntityVisibility))
        .id();
    let server_entity2 = server_app
        .world_mut()
        .spawn((Replicated, EntityVisibilityAfterFirst))
        .id();
    let server_entity3 = server_app
        .world_mut()
        .spawn((Replicated, EntityVisibilityAlwaysPresent))
        .id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    server_app.world_mut().despawn(server_entity1);
    server_app.world_mut().despawn(server_entity2);
    server_app.world_mut().despawn(server_entity3);

    server_app.update();

    let mut messages = server_app.world_mut().resource_mut::<ServerMessages>();
    assert_eq!(
        messages.drain_sent().len(),
        0,
        "client shouldn't receive despawns for hidden entities"
    );
}

#[test]
fn visibility_lose() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .add_visibility_filter::<EntityVisibility>()
        .add_visibility_filter::<EntityVisibilityAfterFirst>()
        .add_visibility_filter::<EntityVisibilityAlwaysPresent>()
        .finish();
    }

    server_app.connect_client(&mut client_app);

    let client = **client_app.world().resource::<TestClientEntity>();
    server_app.world_mut().entity_mut(client).insert((
        EntityVisibility,
        EntityVisibilityAfterFirst,
        EntityVisibilityAlwaysPresent,
    ));

    server_app.world_mut().spawn((Replicated, EntityVisibility));
    server_app
        .world_mut()
        .spawn((Replicated, EntityVisibilityAfterFirst));
    server_app
        .world_mut()
        .spawn((Replicated, EntityVisibilityAlwaysPresent));

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    let mut remote = client_app.world_mut().query::<&Remote>();
    assert_eq!(remote.iter(client_app.world()).len(), 3);

    server_app.world_mut().entity_mut(client).remove::<(
        EntityVisibility,
        EntityVisibilityAfterFirst,
        EntityVisibilityAlwaysPresent,
    )>();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert_eq!(
        remote.iter(client_app.world()).len(),
        2,
        "client should receive despawn only for the entity \
        with `WhileVisible` lifetime"
    );
}

#[test]
fn visibility_lose_with_component_scope() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .replicate::<TestComponent>()
        .add_visibility_filter::<EntityVisibility>()
        .add_visibility_filter::<ComponentVisibility>()
        .finish();
    }

    server_app.connect_client(&mut client_app);

    let client = **client_app.world().resource::<TestClientEntity>();
    server_app
        .world_mut()
        .entity_mut(client)
        .insert((EntityVisibility, ComponentVisibility));

    server_app.world_mut().spawn((
        Replicated,
        TestComponent,
        EntityVisibility,
        ComponentVisibility,
    ));

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    let mut components = client_app.world_mut().query::<&TestComponent>();
    assert_eq!(components.iter(client_app.world()).len(), 1);

    server_app
        .world_mut()
        .entity_mut(client)
        .remove::<(EntityVisibility, ComponentVisibility)>();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert_eq!(components.iter(client_app.world()).len(), 0);
}

#[test]
fn with_visibility_gain_and_signature() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .add_visibility_filter::<EntityVisibility>()
        .finish();
    }

    server_app.connect_client(&mut client_app);

    // Remove visibility filter to make the entity visible and pause replication.
    server_app
        .world_mut()
        .spawn((Replicated, EntityVisibility, Signature::from(0)))
        .remove::<(Replicated, EntityVisibility)>();

    server_app.update();

    let mut messages = server_app.world_mut().resource_mut::<ServerMessages>();
    assert_eq!(messages.drain_sent().len(), 0);
}

#[derive(Component, Deserialize, Serialize)]
struct TestComponent;

#[derive(Resource, Deserialize, Serialize)]
struct TestResource;

#[derive(Component)]
#[component(immutable)]
struct EntityVisibility;

impl VisibilityFilter for EntityVisibility {
    type ClientComponent = Self;
    type Scope = Entity;

    fn is_visible(&self, _client: Entity, component: Option<&Self::ClientComponent>) -> bool {
        component.is_some()
    }
}

#[derive(Component)]
#[component(immutable)]
struct EntityVisibilityAfterFirst;

impl VisibilityFilter for EntityVisibilityAfterFirst {
    type ClientComponent = Self;
    type Scope = Entity;
    const LIFETIME: ScopeLifetime = ScopeLifetime::AfterFirstVisibility;

    fn is_visible(&self, _client: Entity, component: Option<&Self::ClientComponent>) -> bool {
        component.is_some()
    }
}

#[derive(Component)]
#[component(immutable)]
struct EntityVisibilityAlwaysPresent;

impl VisibilityFilter for EntityVisibilityAlwaysPresent {
    type ClientComponent = Self;
    type Scope = Entity;
    const LIFETIME: ScopeLifetime = ScopeLifetime::AlwaysPresent;

    fn is_visible(&self, _client: Entity, component: Option<&Self::ClientComponent>) -> bool {
        component.is_some()
    }
}

#[derive(Component)]
#[component(immutable)]
struct ComponentVisibility;

impl VisibilityFilter for ComponentVisibility {
    type ClientComponent = Self;
    type Scope = SingleComponent<TestComponent>;

    fn is_visible(&self, _client: Entity, component: Option<&Self::ClientComponent>) -> bool {
        component.is_some()
    }
}

#[test]
fn unmatched_signature_with_hierarchy() {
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

    let server_parent = server_app.world_mut().spawn(Replicated).id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    let client_parent = *client_app
        .world()
        .resource::<ServerEntityMap>()
        .to_client()
        .get(&server_parent)
        .unwrap();

    // A client entity waiting to be matched with a server entity by its signature,
    // spawned under the replicated parent.
    let client_child = client_app
        .world_mut()
        .spawn((Signature::from(0), ChildOf(client_parent)))
        .id();

    // The parent's despawn takes the child with it, inside the replication receive.
    server_app.world_mut().despawn(server_parent);

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    assert!(client_app.world().get_entity(client_child).is_err());

    // A server entity with the same signature must not be matched to the despawned child.
    server_app
        .world_mut()
        .spawn((Replicated, Signature::from(0)));

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    let mut remote = client_app.world_mut().query::<&Remote>();
    assert_eq!(remote.iter(client_app.world()).len(), 1);
}

#[test]
fn unmatched_signature_despawned_by_observer() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .replicate::<TestComponent>()
        .finish();
    }

    server_app.connect_client(&mut client_app);

    // Despawned while inserting a replicated component, outside of the despawns.
    let client_entity = client_app.world_mut().spawn(Signature::from(0)).id();
    client_app.add_observer(
        move |_on: On<Insert<TestComponent>>, mut commands: Commands| {
            commands.entity(client_entity).despawn();
        },
    );

    server_app.world_mut().spawn((Replicated, TestComponent));

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    assert!(client_app.world().get_entity(client_entity).is_err());

    server_app
        .world_mut()
        .spawn((Replicated, Signature::from(0)));

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    let mut remote = client_app.world_mut().query::<&Remote>();
    assert_eq!(remote.iter(client_app.world()).len(), 2);
}

#[test]
fn signature_removal_keeps_mapping() {
    let mut server_app = App::new();
    let mut client_app = App::new();
    for app in [&mut server_app, &mut client_app] {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        ))
        .replicate::<TestComponent>()
        .finish();
    }

    server_app.connect_client(&mut client_app);

    let client_entity = client_app.world_mut().spawn(Signature::from(0)).id();
    let server_entity = server_app
        .world_mut()
        .spawn((Replicated, Signature::from(0)))
        .id();

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();
    server_app.exchange_with_client(&mut client_app);

    // Removed during receive without despawning the entity.
    client_app.add_observer(
        |insert: On<Insert<TestComponent>>, mut commands: Commands| {
            commands.entity(insert.entity).remove::<Signature>();
        },
    );

    server_app
        .world_mut()
        .entity_mut(server_entity)
        .insert(TestComponent);

    server_app.update();
    server_app.exchange_with_client(&mut client_app);
    client_app.update();

    assert!(
        !client_app
            .world()
            .entity(client_entity)
            .contains::<Signature>()
    );

    let entity_map = client_app.world().resource::<ServerEntityMap>();
    assert_eq!(
        entity_map.to_client().get(&server_entity),
        Some(&client_entity)
    );
}
