package eu.makoclient.oracle;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import io.netty.buffer.Unpooled;
import java.io.File;
import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import com.mojang.authlib.GameProfile;
import eu.makoclient.oracle.mixin.ClientPlayerEntityAccessor;
import eu.makoclient.oracle.mixin.ClientPlayerInteractionManagerAccessor;
import net.minecraft.block.Block;
import net.minecraft.block.BlockState;
import net.minecraft.enchantment.Enchantment;
import eu.makoclient.oracle.mixin.EntityAccessor;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.sound.SoundCategory;
import net.minecraft.client.sound.SoundInstance;
import net.minecraft.client.option.GameOptions;
import net.minecraft.client.option.KeyBinding;
import net.minecraft.entity.Entity;
import net.minecraft.entity.EntityType;
import net.minecraft.entity.effect.StatusEffect;
import net.minecraft.entity.effect.StatusEffectInstance;
import net.minecraft.entity.passive.PigEntity;
import net.minecraft.entity.player.ClientPlayerEntity;
import net.minecraft.entity.player.OtherClientPlayerEntity;
import net.minecraft.entity.player.ServerPlayerEntity;
import net.minecraft.item.Item;
import net.minecraft.item.ItemStack;
import net.minecraft.network.Packet;
import net.minecraft.network.packet.c2s.play.ClientCommandC2SPacket;
import net.minecraft.network.packet.c2s.play.HandSwingC2SPacket;
import net.minecraft.network.packet.c2s.play.PlayerInteractEntityC2SPacket;
import net.minecraft.network.packet.c2s.play.PlayerActionC2SPacket;
import net.minecraft.network.packet.c2s.play.PlayerInteractBlockC2SPacket;
import net.minecraft.util.PacketByteBuf;
import net.minecraft.network.packet.c2s.play.UpdateSelectedSlotC2SPacket;
import net.minecraft.network.packet.c2s.play.PlayerMoveC2SPacket;
import net.minecraft.network.packet.s2c.play.EntityStatusS2CPacket;
import net.minecraft.network.packet.s2c.play.GameStateChangeS2CPacket;
import net.minecraft.network.packet.s2c.play.HealthUpdateS2CPacket;
import net.minecraft.network.packet.s2c.play.ScreenHandlerSlotUpdateS2CPacket;
import net.minecraft.network.packet.s2c.play.HeldItemChangeS2CPacket;
import net.minecraft.network.packet.s2c.play.PlayerAbilitiesS2CPacket;
import net.minecraft.server.integrated.IntegratedServer;
import net.minecraft.server.world.ServerWorld;
import net.minecraft.util.hit.BlockHitResult;
import net.minecraft.util.math.BlockPos;
import net.minecraft.util.math.Box;
import net.minecraft.world.level.LevelGeneratorType;
import net.minecraft.world.level.LevelInfo;

public final class Oracle {
	private static final Oracle INSTANCE = new Oracle();
	private static final String WORLD = "mako-oracle";
	private static final String VOID_PRESET = "3;minecraft:air;1;";
	private static final int MAX_WAIT_TICKS = 400;
	private static final int FIRST_ENTITY_ID = 90000;

	private enum Phase { BOOT, WAIT_WORLD, SETUP, WAIT_SETUP, SETTLE, RUN, DONE }

	private final Gson gson = new GsonBuilder().disableHtmlEscaping().create();
	private final List<File> scenarioFiles = new ArrayList<>();
	private final File outDir;
	private final boolean enabled;

	private Phase phase = Phase.BOOT;
	private int index = -1;
	private Scenario scenario;
	private Scenario previous;
	private int waited;
	private int settled;
	private int tick;
	private List<Map<String, Object>> trace;
	private Input current;
	private float yaw;
	private float pitch;
	private List<Map<String, Object>> packets = new ArrayList<>();
	private boolean capturing;
	private final List<Entity> targets = new ArrayList<>();
	private List<Map<String, Object>> boxes;
	private boolean combat;
	private boolean focused;
	private boolean creativeNow;
	private ItemStack lastHeld;
	private Thread tickThread;
	private List<Map<String, Object>> received = new ArrayList<>();
	private List<Map<String, Object>> sounds = new ArrayList<>();
	private boolean inSoundPacket;

	public static Oracle get() {
		return INSTANCE;
	}

	private Oracle() {
		String scenarios = System.getProperty("mako.oracle.scenarios");
		String out = System.getProperty("mako.oracle.out");
		enabled = scenarios != null && out != null;
		outDir = out == null ? null : new File(out);
		if (enabled) {
			File[] files = new File(scenarios).listFiles((dir, name) -> name.endsWith(".json"));
			if (files == null) {
				throw new IllegalStateException("no scenario directory: " + scenarios);
			}
			Arrays.sort(files);
			scenarioFiles.addAll(Arrays.asList(files));
			outDir.mkdirs();
			log("loaded " + scenarioFiles.size() + " scenarios");
		}
	}

	public void beforeTick(MinecraftClient mc) {
		if (!enabled) {
			return;
		}
		tickThread = Thread.currentThread();
		switch (phase) {
			case BOOT:
				boot(mc);
				break;
			case WAIT_WORLD:
				if (mc.player != null && mc.world != null && serverPlayer(mc) != null) {
					next(mc);
				}
				break;
			case SETUP:
				setup(mc);
				break;
			case SETTLE:
				pinRotation(mc);
				break;
			case RUN:
				runEvents(mc);
				applyInput(mc, scenario.inputAt(tick));
				if (combat) {
					mc.focused = true;
					boxes = targetBoxes();
				}
				packets = new ArrayList<>();
				sounds = new ArrayList<>();
				capturing = true;
				break;
			default:
				releaseKeys(mc);
				break;
		}
	}

	public void afterTick(MinecraftClient mc) {
		if (!enabled) {
			return;
		}
		switch (phase) {
			case WAIT_SETUP:
				if (++waited > MAX_WAIT_TICKS) {
					fail(mc, "scenario setup did not reach the client");
				} else if (setupVisible(mc)) {
					phase = Phase.SETTLE;
					settled = 0;
					yaw = scenario.start.yaw;
					pitch = scenario.start.pitch;
					pinRotation(mc);
					spawnTargets(mc);
				}
				break;
			case SETTLE:
				if (++settled >= scenario.settle) {
					trace = new ArrayList<>();
					Map<String, Object> initial = snapshot(mc.player, -1);
					ClientPlayerEntityAccessor sent = (ClientPlayerEntityAccessor) mc.player;
					Map<String, Object> last = new LinkedHashMap<>();
					last.put("x", bits(sent.makoLastX()));
					last.put("y", bits(sent.makoLastY()));
					last.put("z", bits(sent.makoLastZ()));
					last.put("yaw", Integer.toHexString(Float.floatToRawIntBits(sent.makoLastYaw())));
					last.put("pitch", Integer.toHexString(Float.floatToRawIntBits(sent.makoLastPitch())));
					last.put("ticks_since_position", sent.makoTicksSincePosition());
					last.put("sprinting", sent.makoLastSprinting());
					last.put("sneaking", sent.makoLastSneaking());
					initial.put("last_sent", last);
					if (scenario.sounds) {
						EntityAccessor entity = (EntityAccessor) mc.player;
						Map<String, Object> sound = new LinkedHashMap<>();
						sound.put("step_distance", Integer.toHexString(Float.floatToRawIntBits(entity.makoStepDistance())));
						sound.put("next_step", entity.makoNextStep());
						sound.put("in_water", entity.makoTouchingWater());
						sound.put("fall_distance", Integer.toHexString(Float.floatToRawIntBits(mc.player.fallDistance)));
						initial.put("sound_state", sound);
					}
					trace.add(initial);
					lastHeld = mc.player.inventory.getInvStack(mc.player.inventory.selectedSlot);
					tick = 0;
					received = new ArrayList<>();
					phase = Phase.RUN;
				}
				break;
			case RUN:
				if (!mc.player.isAlive()) {
					fail(mc, "player died");
					break;
				}
				capturing = false;
				Map<String, Object> state = snapshot(mc.player, tick);
				state.put("packets", packets);
				if (scenario.sounds) {
					state.put("sounds", sounds);
				}
				if (scenario.probe.length > 0) {
					List<Integer> probed = new ArrayList<>();
					for (int[] at : scenario.probe) {
						BlockState probeState = mc.world.getBlockState(new BlockPos(at[0], at[1], at[2]));
						Block probeBlock = probeState.getBlock();
						probed.add(Block.getIdByBlock(probeBlock) << 4 | probeBlock.getData(probeState));
					}
					state.put("probe", probed);
				}
				if (scenario.usesItems()) {
					ItemStack stack = mc.player.inventory.getInvStack(mc.player.inventory.selectedSlot);
					Map<String, Object> held = new LinkedHashMap<>();
					held.put("item", stack == null ? -1 : Item.getRawId(stack.getItem()));
					held.put("count", stack == null ? 0 : stack.count);
					held.put("damage", stack == null ? 0 : stack.getData());
					state.put("held", held);
					state.put("using", mc.player.isUsingItem());
					state.put("use_ticks", mc.player.getItemUseTicks());
					state.put("food", mc.player.getHungerManager().getFoodLevel());
					state.put("received", received);
					received = new ArrayList<>();
				}
				if (!scenario.events.isEmpty()) {
					ItemStack held = mc.player.inventory.getInvStack(mc.player.inventory.selectedSlot);
					state.put("selected", mc.player.inventory.selectedSlot);
					state.put("stack_changed", held != lastHeld);
					lastHeld = held;
				}
				if (combat) {
					state.put("entities", boxes);
					state.put("target", target(mc.result));
				}
				trace.add(state);
				tick++;
				if (tick >= scenario.totalTicks()) {
					releaseKeys(mc);
					mc.focused = focused;
					removeTargets(mc);
					write();
					next(mc);
				}
				break;
			default:
				break;
		}
	}

	private void boot(MinecraftClient mc) {
		if (mc.world != null || mc.currentScreen == null) {
			return;
		}
		GameOptions options = mc.options;
		options.pauseOnLostFocus = false;
		options.setSoundVolume(SoundCategory.MASTER, 0.0F);
		File saves = new File(mc.runDirectory, "saves/" + WORLD);
		deleteTree(saves);
		LevelInfo info = new LevelInfo(0L, LevelInfo.GameMode.SURVIVAL, false, false, LevelGeneratorType.FLAT)
				.setGeneratorOptions(VOID_PRESET);
		mc.startIntegratedServer(WORLD, WORLD, info);
		phase = Phase.WAIT_WORLD;
		log("creating oracle world");
	}

	private void next(MinecraftClient mc) {
		previous = scenario;
		index++;
		if (index >= scenarioFiles.size()) {
			phase = Phase.DONE;
			log("all scenarios recorded");
			mc.scheduleStop();
			return;
		}
		File file = scenarioFiles.get(index);
		try (Reader reader = Files.newBufferedReader(file.toPath(), StandardCharsets.UTF_8)) {
			scenario = gson.fromJson(reader, Scenario.class);
		} catch (IOException e) {
			throw new IllegalStateException("cannot read " + file, e);
		}
		scenario.validate(file.getName());
		combat = scenario.combat();
		focused = mc.focused;
		log("scenario " + scenario.name);
		phase = Phase.SETUP;
	}

	private void setup(MinecraftClient mc) {
		IntegratedServer server = mc.getServer();
		Scenario clear = previous;
		Scenario target = scenario;
		phase = Phase.WAIT_SETUP;
		waited = 0;
		ClientPlayerInteractionManagerAccessor digging = (ClientPlayerInteractionManagerAccessor) mc.interactionManager;
		digging.makoSetBreaking(false);
		digging.makoSetCooldown(0);
		digging.makoSetProgress(0.0F);
		digging.makoSetBreakingPos(new BlockPos(-1, -1, -1));
		mc.player.inventory.selectedSlot = target.selected;
		server.submit(() -> {
			ServerWorld world = server.getWorld(0);
			if (clear != null) {
				for (Scenario.Box box : clear.blocks) {
					fill(world, box, Block.getById(0).getDefaultState());
				}
				if (clear.probe.length > 0) {
					Scenario.Box area = new Scenario.Box();
					area.from = new int[] {-4, 4, -3};
					area.to = new int[] {4, 12, 8};
					fill(world, area, Block.getById(0).getDefaultState());
				}
			}
			for (Scenario.Box box : target.blocks) {
				fill(world, box, Block.getById(box.id).stateFromData(box.meta));
			}
			ServerPlayerEntity player = server.getPlayerManager().getPlayers().get(0);
			player.getHungerManager().setFoodLevel(target.food);
			player.setHealth(20.0F);
			player.extinguish();
			player.clearStatusEffects();
			player.addStatusEffect(new StatusEffectInstance(StatusEffect.FIRE_RESISTANCE.getId(), 1000000, 0, false, false));
			for (Scenario.Effect effect : target.effects) {
				player.addStatusEffect(new StatusEffectInstance(effect.id, effect.duration, effect.amplifier, false, false));
			}
			player.inventory.clear();
			for (Scenario.Stack stack : target.hotbar) {
				player.inventory.setInvStack(stack.slot, stack(stack));
			}
			for (Scenario.Stack stack : target.armor) {
				player.inventory.armor[stack.slot] = stack(stack);
			}
			if (target.creative != creativeNow) {
				LevelInfo.GameMode mode = target.creative ? LevelInfo.GameMode.CREATIVE : LevelInfo.GameMode.SURVIVAL;
				player.interactionManager.setGameMode(mode);
				player.networkHandler.sendPacket(new GameStateChangeS2CPacket(3, (float) mode.getId()));
				player.networkHandler.sendPacket(new PlayerAbilitiesS2CPacket(player.abilities));
				creativeNow = target.creative;
			}
			player.networkHandler.requestTeleport(target.start.x, target.start.y, target.start.z,
					target.start.yaw, target.start.pitch);
		});
	}

	private void runEvents(MinecraftClient mc) {
		for (Scenario.Event event : scenario.events) {
			if (event.tick != tick) {
				continue;
			}
			IntegratedServer server = mc.getServer();
			if (event.replace != null) {
				Scenario.Stack spec = event.replace;
				server.submit(() -> serverPlayer(mc).inventory.setInvStack(spec.slot, stack(spec)));
			}
			if (event.heldSlot != null) {
				int slot = event.heldSlot;
				server.submit(() -> {
					ServerPlayerEntity player = serverPlayer(mc);
					player.inventory.selectedSlot = slot;
					player.networkHandler.sendPacket(new HeldItemChangeS2CPacket(slot));
				});
			}
			if (event.clientEffect != null) {
				Scenario.Effect effect = event.clientEffect;
				mc.player.addStatusEffect(new StatusEffectInstance(effect.id, effect.duration, effect.amplifier, false, false));
			}
		}
	}

	private static ItemStack stack(Scenario.Stack spec) {
		ItemStack stack = new ItemStack(Item.byRawId(spec.item), spec.count, spec.damage);
		for (int[] ench : spec.ench) {
			stack.addEnchantment(Enchantment.byRawId(ench[0]), ench[1]);
		}
		if (spec.name != null) {
			stack.setCustomName(spec.name);
		}
		return stack;
	}

	private boolean setupVisible(MinecraftClient mc) {
		ClientPlayerEntity player = mc.player;
		if (Math.abs(player.x - scenario.start.x) > 1.0E-9 || Math.abs(player.z - scenario.start.z) > 1.0E-9) {
			return false;
		}
		for (Scenario.Stack stack : scenario.hotbar) {
			ItemStack seen = mc.player.inventory.getInvStack(stack.slot);
			if (seen == null || Item.getRawId(seen.getItem()) != stack.item || seen.count != stack.count) {
				return false;
			}
		}
		for (Scenario.Stack stack : scenario.armor) {
			ItemStack seen = mc.player.inventory.armor[stack.slot];
			if (seen == null || Item.getRawId(seen.getItem()) != stack.item) {
				return false;
			}
		}
		for (Scenario.Effect effect : scenario.effects) {
			if (!mc.player.hasStatusEffect(effect.id)) {
				return false;
			}
		}
		for (Scenario.Box box : scenario.blocks) {
			if (box.id >= 8 && box.id <= 11) {
				continue;
			}
			Block block = Block.getById(box.id);
			if (!matches(mc.world.getBlockState(new BlockPos(box.from[0], box.from[1], box.from[2])), block, box.meta)
					|| !matches(mc.world.getBlockState(new BlockPos(box.to[0], box.to[1], box.to[2])), block, box.meta)) {
				return false;
			}
		}
		return true;
	}

	private static boolean matches(BlockState state, Block block, int meta) {
		return state.getBlock() == block && block.getData(state) == meta;
	}

	private static void fill(ServerWorld world, Scenario.Box box, BlockState state) {
		for (int x = Math.min(box.from[0], box.to[0]); x <= Math.max(box.from[0], box.to[0]); x++) {
			for (int y = Math.min(box.from[1], box.to[1]); y <= Math.max(box.from[1], box.to[1]); y++) {
				for (int z = Math.min(box.from[2], box.to[2]); z <= Math.max(box.from[2], box.to[2]); z++) {
					world.setBlockState(new BlockPos(x, y, z), state);
				}
			}
		}
	}

	private void applyInput(MinecraftClient mc, Input input) {
		current = input;
		GameOptions o = mc.options;
		KeyBinding.setKeyPressed(o.forwardKey.getCode(), input.forward);
		KeyBinding.setKeyPressed(o.backKey.getCode(), input.back);
		KeyBinding.setKeyPressed(o.leftKey.getCode(), input.left);
		KeyBinding.setKeyPressed(o.rightKey.getCode(), input.right);
		KeyBinding.setKeyPressed(o.jumpKey.getCode(), input.jump);
		KeyBinding.setKeyPressed(o.sneakKey.getCode(), input.sneak);
		KeyBinding.setKeyPressed(o.sprintKey.getCode(), input.sprint);
		KeyBinding.setKeyPressed(o.attackKey.getCode(), input.attackHeld);
		KeyBinding.setKeyPressed(o.useKey.getCode(), input.useHeld);
		if (input.useClick) {
			KeyBinding.onKeyPressed(o.useKey.getCode());
		}
		if (input.slot != null) {
			mc.player.inventory.selectedSlot = input.slot;
		}
		if (input.click) {
			KeyBinding.onKeyPressed(o.attackKey.getCode());
		}
		if (input.yaw != null) {
			yaw = input.yaw;
		}
		if (input.pitch != null) {
			pitch = input.pitch;
		}
		pinRotation(mc);
		if (input.velocity != null) {
			mc.player.velocityX = input.velocity[0];
			mc.player.velocityY = input.velocity[1];
			mc.player.velocityZ = input.velocity[2];
		}
	}

	private void spawnTargets(MinecraftClient mc) {
		for (int i = 0; i < scenario.entities.size(); i++) {
			Scenario.Target t = scenario.entities.get(i);
			Entity entity;
			if ("pig".equals(t.type)) {
				entity = new PigEntity(mc.world);
			} else if ("mob".equals(t.type)) {
				entity = EntityType.createInstanceFromRawId(t.id, mc.world);
			} else if ("object".equals(t.type)) {
				entity = EntityType.createInstanceFromName(t.name, mc.world);
			} else {
				entity = new OtherClientPlayerEntity(mc.world, new GameProfile(new UUID(0L, i + 1L), "target" + i));
			}
			if (entity == null) {
				throw new IllegalStateException("cannot create entity " + t.type + " " + t.id + " " + t.name);
			}
			entity.refreshPositionAndAngles(t.x, t.y, t.z, 0.0F, 0.0F);
			mc.world.addEntity(FIRST_ENTITY_ID + i, entity);
			targets.add(entity);
		}
	}

	private void removeTargets(MinecraftClient mc) {
		for (int i = 0; i < targets.size(); i++) {
			mc.world.removeEntity(FIRST_ENTITY_ID + i);
		}
		targets.clear();
	}

	private List<Map<String, Object>> targetBoxes() {
		List<Map<String, Object>> list = new ArrayList<>();
		for (Entity entity : targets) {
			Box box = entity.getBoundingBox();
			Map<String, Object> e = new LinkedHashMap<>();
			e.put("box", Arrays.asList(bits(box.minX), bits(box.minY), bits(box.minZ),
					bits(box.maxX), bits(box.maxY), bits(box.maxZ)));
			e.put("margin", Integer.toHexString(Float.floatToRawIntBits(entity.getTargetingMargin())));
			e.put("player", entity instanceof OtherClientPlayerEntity);
			e.put("collidable", entity.collides());
			e.put("at", Arrays.asList(bits(entity.x), bits(entity.y), bits(entity.z)));
			list.add(e);
		}
		return list;
	}

	private Map<String, Object> target(BlockHitResult result) {
		Map<String, Object> t = new LinkedHashMap<>();
		if (result == null) {
			t.put("type", "NONE");
			return t;
		}
		t.put("type", result.type.name());
		if (result.entity != null) {
			t.put("entity", targets.indexOf(result.entity));
		}
		if (result.type == BlockHitResult.Type.BLOCK && result.getBlockPos() != null) {
			BlockPos block = result.getBlockPos();
			t.put("block", Arrays.asList(block.getX(), block.getY(), block.getZ()));
			t.put("face", result.direction.getId());
		}
		if (result.pos != null) {
			t.put("pos", Arrays.asList(bits(result.pos.x), bits(result.pos.y), bits(result.pos.z)));
		}
		return t;
	}

	private void pinRotation(MinecraftClient mc) {
		mc.player.yaw = yaw;
		mc.player.pitch = pitch;
		mc.player.prevYaw = yaw;
		mc.player.prevPitch = pitch;
	}

	private void releaseKeys(MinecraftClient mc) {
		if (current != null) {
			KeyBinding.releaseAllKeys();
			current = null;
		}
	}

	private boolean receiving() {
		return phase == Phase.RUN && Thread.currentThread() == tickThread;
	}

	public void receivedSlot(ScreenHandlerSlotUpdateS2CPacket packet) {
		if (!receiving()) {
			return;
		}
		Map<String, Object> r = new LinkedHashMap<>();
		ItemStack stack = packet.getItemStack();
		r.put("type", "slot");
		r.put("window", packet.getSyncId());
		r.put("slot", packet.getSlot());
		r.put("item", stack == null ? -1 : Item.getRawId(stack.getItem()));
		r.put("count", stack == null ? 0 : stack.count);
		r.put("damage", stack == null ? 0 : stack.getData());
		received.add(r);
	}

	public void soundPacket(boolean start) {
		if (receiving()) {
			inSoundPacket = start;
		}
	}

	public void soundPlayed(SoundInstance sound) {
		if (!receiving() || scenario == null || !scenario.sounds) {
			return;
		}
		Map<String, Object> s = new LinkedHashMap<>();
		s.put("name", sound.getIdentifier().getPath());
		s.put("volume", Integer.toHexString(Float.floatToRawIntBits(sound.getVolume())));
		s.put("pitch", Integer.toHexString(Float.floatToRawIntBits(sound.getPitch())));
		s.put("x", Integer.toHexString(Float.floatToRawIntBits(sound.getX())));
		s.put("y", Integer.toHexString(Float.floatToRawIntBits(sound.getY())));
		s.put("z", Integer.toHexString(Float.floatToRawIntBits(sound.getZ())));
		s.put("from_server", inSoundPacket);
		sounds.add(s);
	}

	public void receivedStatus(EntityStatusS2CPacket packet) {
		if (!receiving()) {
			return;
		}
		MinecraftClient mc = MinecraftClient.getInstance();
		if (packet.getEntity(mc.world) != mc.player) {
			return;
		}
		Map<String, Object> r = new LinkedHashMap<>();
		r.put("type", "status");
		r.put("status", (int) packet.getStatus());
		received.add(r);
	}

	public void receivedHealth(HealthUpdateS2CPacket packet) {
		if (!receiving()) {
			return;
		}
		Map<String, Object> r = new LinkedHashMap<>();
		r.put("type", "health");
		r.put("food", packet.getFood());
		received.add(r);
	}

	public void sent(Packet<?> packet) {
		if (!capturing) {
			return;
		}
		Map<String, Object> p = new LinkedHashMap<>();
		if (packet instanceof PlayerMoveC2SPacket) {
			PlayerMoveC2SPacket move = (PlayerMoveC2SPacket) packet;
			boolean position = move.isPositionChanged();
			boolean look = move.isLookChanged();
			p.put("type", position && look ? "position_look" : position ? "position" : look ? "look" : "ground");
			if (position) {
				p.put("x", bits(move.getX()));
				p.put("y", bits(move.getY()));
				p.put("z", bits(move.getZ()));
			}
			if (look) {
				p.put("yaw", Integer.toHexString(Float.floatToRawIntBits(move.getYaw())));
				p.put("pitch", Integer.toHexString(Float.floatToRawIntBits(move.getPitch())));
			}
			p.put("on_ground", move.isOnGround());
		} else if (packet instanceof ClientCommandC2SPacket) {
			p.put("type", "action");
			p.put("action", ((ClientCommandC2SPacket) packet).getMode().name());
		} else if (packet instanceof PlayerActionC2SPacket) {
			PlayerActionC2SPacket action = (PlayerActionC2SPacket) packet;
			p.put("type", "dig");
			p.put("action", action.getAction().name());
			BlockPos pos = action.getPos();
			p.put("pos", Arrays.asList(pos.getX(), pos.getY(), pos.getZ()));
			p.put("face", action.getDirection().getId());
		} else if (packet instanceof PlayerInteractBlockC2SPacket) {
			PlayerInteractBlockC2SPacket use = (PlayerInteractBlockC2SPacket) packet;
			p.put("type", "use_item");
			BlockPos at = use.getPos();
			p.put("pos", Arrays.asList(at.getX(), at.getY(), at.getZ()));
			p.put("face", use.getDirectionId());
			PacketByteBuf buf = new PacketByteBuf(Unpooled.buffer());
			try {
				use.write(buf);
			} catch (IOException e) {
				throw new IllegalStateException(e);
			}
			byte[] bytes = new byte[buf.readableBytes()];
			buf.getBytes(buf.readerIndex(), bytes);
			StringBuilder hex = new StringBuilder();
			for (byte b : bytes) {
				hex.append(String.format("%02x", b));
			}
			p.put("wire", hex.toString());
		} else if (packet instanceof UpdateSelectedSlotC2SPacket) {
			p.put("type", "held_item");
			p.put("slot", ((UpdateSelectedSlotC2SPacket) packet).getSelectedSlot());
		} else if (packet instanceof HandSwingC2SPacket) {
			p.put("type", "swing");
		} else if (packet instanceof PlayerInteractEntityC2SPacket) {
			PlayerInteractEntityC2SPacket use = (PlayerInteractEntityC2SPacket) packet;
			p.put("type", "use_entity");
			p.put("action", use.getType().name());
			p.put("entity", targets.indexOf(use.getEntity(MinecraftClient.getInstance().world)));
			if (use.getType() == PlayerInteractEntityC2SPacket.Type.INTERACT_AT) {
				p.put("hit", Arrays.asList(
						Integer.toHexString(Float.floatToRawIntBits((float) use.getHitPosition().x)),
						Integer.toHexString(Float.floatToRawIntBits((float) use.getHitPosition().y)),
						Integer.toHexString(Float.floatToRawIntBits((float) use.getHitPosition().z))));
			}
		} else {
			return;
		}
		packets.add(p);
	}

	private static Map<String, Object> snapshot(ClientPlayerEntity p, int tick) {
		Map<String, Object> s = new LinkedHashMap<>();
		s.put("tick", tick);
		s.put("x", bits(p.x));
		s.put("y", bits(p.y));
		s.put("z", bits(p.z));
		s.put("motion_x", bits(p.velocityX));
		s.put("motion_y", bits(p.velocityY));
		s.put("motion_z", bits(p.velocityZ));
		s.put("yaw", Integer.toHexString(Float.floatToRawIntBits(p.yaw)));
		s.put("pitch", Integer.toHexString(Float.floatToRawIntBits(p.pitch)));
		s.put("on_ground", p.onGround);
		s.put("sprinting", p.isSprinting());
		s.put("sneaking", p.isSneaking());
		s.put("collided_horizontally", p.horizontalCollision);
		return s;
	}

	private static String bits(double value) {
		return Long.toHexString(Double.doubleToRawLongBits(value));
	}

	private void write() {
		Map<String, Object> out = new LinkedHashMap<>();
		out.put("scenario", scenario.name);
		out.put("version", "1.8.9");
		out.put("ticks", trace);
		File file = new File(outDir, scenario.name + ".json");
		try (Writer writer = Files.newBufferedWriter(file.toPath(), StandardCharsets.UTF_8)) {
			gson.toJson(out, writer);
		} catch (IOException e) {
			throw new IllegalStateException("cannot write " + file, e);
		}
		log("wrote " + file);
	}

	private void fail(MinecraftClient mc, String reason) {
		log("FAILED " + scenario.name + ": " + reason);
		phase = Phase.DONE;
		mc.scheduleStop();
	}

	private static ServerPlayerEntity serverPlayer(MinecraftClient mc) {
		IntegratedServer server = mc.getServer();
		if (server == null || server.getPlayerManager() == null) {
			return null;
		}
		List<ServerPlayerEntity> players = server.getPlayerManager().getPlayers();
		return players.isEmpty() ? null : players.get(0);
	}

	private static void deleteTree(File file) {
		File[] children = file.listFiles();
		if (children != null) {
			for (File child : children) {
				deleteTree(child);
			}
		}
		file.delete();
	}

	private static void log(String message) {
		System.out.println("[mako-oracle] " + message);
	}
}
