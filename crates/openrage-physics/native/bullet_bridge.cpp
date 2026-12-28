// The collision report has to survive the border crossing.
// Minimal OpenRage-owned C ABI over the pinned official Bullet source submodule.
// Do not expose Bullet C++ types across the Rust boundary.
#include <btBulletDynamicsCommon.h>
#include <vector>

struct or_bullet_world {
  btDefaultCollisionConfiguration configuration;
  btCollisionDispatcher dispatcher{&configuration};
  btDbvtBroadphase broadphase;
  btSequentialImpulseConstraintSolver solver;
  btDiscreteDynamicsWorld world{&dispatcher, &broadphase, &solver, &configuration};
  std::vector<btCollisionShape*> shapes;
  std::vector<btDefaultMotionState*> motions;
  std::vector<btRigidBody*> bodies;
  std::vector<btTypedConstraint*> constraints;

  or_bullet_world() { world.setGravity(btVector3(0.0f, 0.0f, -9.81f)); }
  ~or_bullet_world() {
    for (auto* constraint : constraints) { world.removeConstraint(constraint); delete constraint; }
    for (auto* body : bodies) { world.removeRigidBody(body); delete body; }
    for (auto* motion : motions) delete motion;
    for (auto* shape : shapes) delete shape;
  }
};

extern "C" {
or_bullet_world* or_bullet_world_new() { return new or_bullet_world(); }
void or_bullet_world_destroy(or_bullet_world* world) { delete world; }
int or_bullet_world_add_sphere(or_bullet_world* world, float radius, float mass, float x, float y, float z) {
  if (!world || radius <= 0.0f || mass < 0.0f) return -1;
  auto* shape = new btSphereShape(radius);
  btTransform transform; transform.setIdentity(); transform.setOrigin(btVector3(x, y, z));
  auto* motion = new btDefaultMotionState(transform);
  btVector3 inertia(0, 0, 0); if (mass > 0.0f) shape->calculateLocalInertia(mass, inertia);
  btRigidBody::btRigidBodyConstructionInfo info(mass, motion, shape, inertia);
  auto* body = new btRigidBody(info);
  world->shapes.push_back(shape); world->motions.push_back(motion); world->bodies.push_back(body);
  world->world.addRigidBody(body); return static_cast<int>(world->bodies.size() - 1);
}
int or_bullet_world_add_capsule(or_bullet_world* world, float radius, float height, float mass, float x, float y, float z) {
  if (!world || radius <= 0.0f || height < 0.0f || mass < 0.0f) return -1;
  auto* shape = new btCapsuleShapeZ(radius, height);
  btTransform transform; transform.setIdentity(); transform.setOrigin(btVector3(x, y, z));
  auto* motion = new btDefaultMotionState(transform);
  btVector3 inertia(0, 0, 0); if (mass > 0.0f) shape->calculateLocalInertia(mass, inertia);
  btRigidBody::btRigidBodyConstructionInfo info(mass, motion, shape, inertia);
  auto* body = new btRigidBody(info);
  world->shapes.push_back(shape); world->motions.push_back(motion); world->bodies.push_back(body);
  world->world.addRigidBody(body); return static_cast<int>(world->bodies.size() - 1);
}
int or_bullet_world_add_cone_twist(or_bullet_world* world, int parent, int child, float parent_z, float child_z, float swing, float twist) {
  if (!world || parent < 0 || child < 0 || static_cast<size_t>(parent) >= world->bodies.size() || static_cast<size_t>(child) >= world->bodies.size()) return -1;
  btTransform a; a.setIdentity(); a.setOrigin(btVector3(0, 0, parent_z));
  btTransform b; b.setIdentity(); b.setOrigin(btVector3(0, 0, child_z));
  auto* joint = new btConeTwistConstraint(*world->bodies[static_cast<size_t>(parent)], *world->bodies[static_cast<size_t>(child)], a, b);
  joint->setLimit(swing, swing, twist);
  world->constraints.push_back(joint); world->world.addConstraint(joint, true);
  return static_cast<int>(world->constraints.size() - 1);
}
int or_bullet_world_apply_torque(or_bullet_world* world, int index, float x, float y, float z) {
  if (!world || index < 0 || static_cast<size_t>(index) >= world->bodies.size()) return -1;
  auto* body = world->bodies[static_cast<size_t>(index)];
  body->activate(true); body->applyTorque(btVector3(x, y, z)); return 0;
}
int or_bullet_world_step(or_bullet_world* world, float seconds, int max_substeps) {
  if (!world || seconds < 0.0f) return -1;
  return world->world.stepSimulation(seconds, max_substeps, 1.0f / 60.0f);
}
int or_bullet_world_body_position(or_bullet_world* world, int index, float* x, float* y, float* z) {
  if (!world || index < 0 || static_cast<size_t>(index) >= world->bodies.size() || !x || !y || !z) return -1;
  btTransform transform; world->bodies[static_cast<size_t>(index)]->getMotionState()->getWorldTransform(transform);
  const auto origin = transform.getOrigin(); *x = origin.x(); *y = origin.y(); *z = origin.z(); return 0;
}
}
