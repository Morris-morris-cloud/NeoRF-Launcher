// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'content.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$NeoRFContentStreamEvent {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFContentStreamEvent);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'NeoRFContentStreamEvent()';
}


}

/// @nodoc
class $NeoRFContentStreamEventCopyWith<$Res>  {
$NeoRFContentStreamEventCopyWith(NeoRFContentStreamEvent _, $Res Function(NeoRFContentStreamEvent) __);
}


/// Adds pattern-matching-related methods to [NeoRFContentStreamEvent].
extension NeoRFContentStreamEventPatterns on NeoRFContentStreamEvent {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( NeoRFContentStreamEvent_Event value)?  event,TResult Function( NeoRFContentStreamEvent_Completed value)?  completed,TResult Function( NeoRFContentStreamEvent_Failed value)?  failed,required TResult orElse(),}){
final _that = this;
switch (_that) {
case NeoRFContentStreamEvent_Event() when event != null:
return event(_that);case NeoRFContentStreamEvent_Completed() when completed != null:
return completed(_that);case NeoRFContentStreamEvent_Failed() when failed != null:
return failed(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( NeoRFContentStreamEvent_Event value)  event,required TResult Function( NeoRFContentStreamEvent_Completed value)  completed,required TResult Function( NeoRFContentStreamEvent_Failed value)  failed,}){
final _that = this;
switch (_that) {
case NeoRFContentStreamEvent_Event():
return event(_that);case NeoRFContentStreamEvent_Completed():
return completed(_that);case NeoRFContentStreamEvent_Failed():
return failed(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( NeoRFContentStreamEvent_Event value)?  event,TResult? Function( NeoRFContentStreamEvent_Completed value)?  completed,TResult? Function( NeoRFContentStreamEvent_Failed value)?  failed,}){
final _that = this;
switch (_that) {
case NeoRFContentStreamEvent_Event() when event != null:
return event(_that);case NeoRFContentStreamEvent_Completed() when completed != null:
return completed(_that);case NeoRFContentStreamEvent_Failed() when failed != null:
return failed(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( NeoRFLaunchEventView event)?  event,TResult Function( NeoRFContentInstallResult result)?  completed,TResult Function( String message)?  failed,required TResult orElse(),}) {final _that = this;
switch (_that) {
case NeoRFContentStreamEvent_Event() when event != null:
return event(_that.event);case NeoRFContentStreamEvent_Completed() when completed != null:
return completed(_that.result);case NeoRFContentStreamEvent_Failed() when failed != null:
return failed(_that.message);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( NeoRFLaunchEventView event)  event,required TResult Function( NeoRFContentInstallResult result)  completed,required TResult Function( String message)  failed,}) {final _that = this;
switch (_that) {
case NeoRFContentStreamEvent_Event():
return event(_that.event);case NeoRFContentStreamEvent_Completed():
return completed(_that.result);case NeoRFContentStreamEvent_Failed():
return failed(_that.message);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( NeoRFLaunchEventView event)?  event,TResult? Function( NeoRFContentInstallResult result)?  completed,TResult? Function( String message)?  failed,}) {final _that = this;
switch (_that) {
case NeoRFContentStreamEvent_Event() when event != null:
return event(_that.event);case NeoRFContentStreamEvent_Completed() when completed != null:
return completed(_that.result);case NeoRFContentStreamEvent_Failed() when failed != null:
return failed(_that.message);case _:
  return null;

}
}

}

/// @nodoc


class NeoRFContentStreamEvent_Event extends NeoRFContentStreamEvent {
  const NeoRFContentStreamEvent_Event({required this.event}): super._();
  

 final  NeoRFLaunchEventView event;

/// Create a copy of NeoRFContentStreamEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NeoRFContentStreamEvent_EventCopyWith<NeoRFContentStreamEvent_Event> get copyWith => _$NeoRFContentStreamEvent_EventCopyWithImpl<NeoRFContentStreamEvent_Event>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFContentStreamEvent_Event&&(identical(other.event, event) || other.event == event));
}


@override
int get hashCode {
    return Object.hash(runtimeType,event);
}

@override
String toString() {
    return 'NeoRFContentStreamEvent.event(event: $event)';
}


}

/// @nodoc
abstract mixin class $NeoRFContentStreamEvent_EventCopyWith<$Res> implements $NeoRFContentStreamEventCopyWith<$Res> {
  factory $NeoRFContentStreamEvent_EventCopyWith(NeoRFContentStreamEvent_Event value, $Res Function(NeoRFContentStreamEvent_Event) _then) = _$NeoRFContentStreamEvent_EventCopyWithImpl;
@useResult
$Res call({
 NeoRFLaunchEventView event
});


$NeoRFLaunchEventViewCopyWith<$Res> get event;

}
/// @nodoc
class _$NeoRFContentStreamEvent_EventCopyWithImpl<$Res>
    implements $NeoRFContentStreamEvent_EventCopyWith<$Res> {
  _$NeoRFContentStreamEvent_EventCopyWithImpl(this._self, this._then);

  final NeoRFContentStreamEvent_Event _self;
  final $Res Function(NeoRFContentStreamEvent_Event) _then;

/// Create a copy of NeoRFContentStreamEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? event = null,}) {
  return _then(NeoRFContentStreamEvent_Event(
event: null == event ? _self.event : event // ignore: cast_nullable_to_non_nullable
as NeoRFLaunchEventView,
  ));
}

/// Create a copy of NeoRFContentStreamEvent
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$NeoRFLaunchEventViewCopyWith<$Res> get event {
  
  return $NeoRFLaunchEventViewCopyWith<$Res>(_self.event, (value) {
    return _then(_self.copyWith(event: value));
  });
}
}

/// @nodoc


class NeoRFContentStreamEvent_Completed extends NeoRFContentStreamEvent {
  const NeoRFContentStreamEvent_Completed({required this.result}): super._();
  

 final  NeoRFContentInstallResult result;

/// Create a copy of NeoRFContentStreamEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NeoRFContentStreamEvent_CompletedCopyWith<NeoRFContentStreamEvent_Completed> get copyWith => _$NeoRFContentStreamEvent_CompletedCopyWithImpl<NeoRFContentStreamEvent_Completed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFContentStreamEvent_Completed&&(identical(other.result, result) || other.result == result));
}


@override
int get hashCode {
    return Object.hash(runtimeType,result);
}

@override
String toString() {
    return 'NeoRFContentStreamEvent.completed(result: $result)';
}


}

/// @nodoc
abstract mixin class $NeoRFContentStreamEvent_CompletedCopyWith<$Res> implements $NeoRFContentStreamEventCopyWith<$Res> {
  factory $NeoRFContentStreamEvent_CompletedCopyWith(NeoRFContentStreamEvent_Completed value, $Res Function(NeoRFContentStreamEvent_Completed) _then) = _$NeoRFContentStreamEvent_CompletedCopyWithImpl;
@useResult
$Res call({
 NeoRFContentInstallResult result
});




}
/// @nodoc
class _$NeoRFContentStreamEvent_CompletedCopyWithImpl<$Res>
    implements $NeoRFContentStreamEvent_CompletedCopyWith<$Res> {
  _$NeoRFContentStreamEvent_CompletedCopyWithImpl(this._self, this._then);

  final NeoRFContentStreamEvent_Completed _self;
  final $Res Function(NeoRFContentStreamEvent_Completed) _then;

/// Create a copy of NeoRFContentStreamEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? result = null,}) {
  return _then(NeoRFContentStreamEvent_Completed(
result: null == result ? _self.result : result // ignore: cast_nullable_to_non_nullable
as NeoRFContentInstallResult,
  ));
}


}

/// @nodoc


class NeoRFContentStreamEvent_Failed extends NeoRFContentStreamEvent {
  const NeoRFContentStreamEvent_Failed({required this.message}): super._();
  

 final  String message;

/// Create a copy of NeoRFContentStreamEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NeoRFContentStreamEvent_FailedCopyWith<NeoRFContentStreamEvent_Failed> get copyWith => _$NeoRFContentStreamEvent_FailedCopyWithImpl<NeoRFContentStreamEvent_Failed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFContentStreamEvent_Failed&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,message);
}

@override
String toString() {
    return 'NeoRFContentStreamEvent.failed(message: $message)';
}


}

/// @nodoc
abstract mixin class $NeoRFContentStreamEvent_FailedCopyWith<$Res> implements $NeoRFContentStreamEventCopyWith<$Res> {
  factory $NeoRFContentStreamEvent_FailedCopyWith(NeoRFContentStreamEvent_Failed value, $Res Function(NeoRFContentStreamEvent_Failed) _then) = _$NeoRFContentStreamEvent_FailedCopyWithImpl;
@useResult
$Res call({
 String message
});




}
/// @nodoc
class _$NeoRFContentStreamEvent_FailedCopyWithImpl<$Res>
    implements $NeoRFContentStreamEvent_FailedCopyWith<$Res> {
  _$NeoRFContentStreamEvent_FailedCopyWithImpl(this._self, this._then);

  final NeoRFContentStreamEvent_Failed _self;
  final $Res Function(NeoRFContentStreamEvent_Failed) _then;

/// Create a copy of NeoRFContentStreamEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? message = null,}) {
  return _then(NeoRFContentStreamEvent_Failed(
message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
