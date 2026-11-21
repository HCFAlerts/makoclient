package eu.makoclient.oracle.mixin;

import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.entity.player.Input;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

@Mixin(LocalPlayer.class)
public interface LocalPlayerAccessor {
	@Accessor("xLast")
	double makoLastX();

	@Accessor("yLast")
	double makoLastY();

	@Accessor("zLast")
	double makoLastZ();

	@Accessor("yRotLast")
	float makoLastYaw();

	@Accessor("xRotLast")
	float makoLastPitch();

	@Accessor("ticksSinceLastPositionPacketSent")
	int makoTicksSincePosition();

	@Accessor("lastSprinting")
	boolean makoLastSprinting();

	@Accessor("inSneakingPose")
	boolean makoLastSneaking();

	@Accessor("lastOnGround")
	boolean makoLastOnGround();

	@Accessor("lastHorizontalCollision")
	boolean makoLastHorizontalCollision();

	@Accessor("lastPlayerInput")
	Input makoLastInput();
}
