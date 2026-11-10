package eu.makoclient.oracle.mixin;

import net.minecraft.entity.player.ClientPlayerEntity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

@Mixin(ClientPlayerEntity.class)
public interface ClientPlayerEntityAccessor {
	@Accessor("lastX")
	double makoLastX();

	@Accessor("lastBaseY")
	double makoLastY();

	@Accessor("lastZ")
	double makoLastZ();

	@Accessor("lastYaw")
	float makoLastYaw();

	@Accessor("lastPitch")
	float makoLastPitch();

	@Accessor("ticksSinceLastPositionPacketSent")
	int makoTicksSincePosition();

	@Accessor("lastSprinting")
	boolean makoLastSprinting();

	@Accessor("lastIsHoldingSneakKey")
	boolean makoLastSneaking();
}
