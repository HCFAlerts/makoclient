package eu.makoclient.oracle.mixin;

import eu.makoclient.oracle.HandProbe;
import net.minecraft.client.render.entity.PlayerEntityRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(PlayerEntityRenderer.class)
public abstract class PlayerEntityRendererMixin {
	@Inject(method = "renderRightArm", at = @At("HEAD"))
	private void makoRecordRightArm(CallbackInfo ci) {
		HandProbe.recordGl("right_arm");
	}

	@Inject(method = "renderLeftArm", at = @At("HEAD"))
	private void makoRecordLeftArm(CallbackInfo ci) {
		HandProbe.recordGl("left_arm");
	}
}
